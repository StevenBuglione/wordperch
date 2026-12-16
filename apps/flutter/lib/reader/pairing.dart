import 'dart:async';
import 'package:flutter/material.dart';
import '../data/api.dart';
import '../data/pairing.dart';
import '../kit.dart';
import 'components.dart';

class PairScreen extends StatefulWidget {
  const PairScreen(this.api, this.connected, this.changeServer, {super.key});
  final Api api;
  final VoidCallback connected;
  final VoidCallback? changeServer;
  @override
  State<PairScreen> createState() => _PairScreen();
}

class _PairScreen extends State<PairScreen> {
  late final pairing = Pairing(widget.api);
  Json? offer;
  Timer? timer;
  String? error;
  @override
  void initState() {
    super.initState();
    start();
  }

  Future<void> discard(Json value) async {
    try {
      await pairing.cancel(value);
    } on ApiFailure {
      /* codes expire on the server */
    }
  }

  Future<void> start() async {
    if (offer != null) await discard(offer!);
    if (!mounted) return;
    setState(() {
      error = null;
      offer = null;
    });
    try {
      final value = await pairing.request('WordPerch TV');
      if (!mounted) {
        await discard(value);
        return;
      }
      setState(() => offer = value);
      schedule();
    } catch (e) {
      if (mounted) setState(() => error = humanError(e));
    }
  }

  void schedule() {
    timer = Timer(const Duration(seconds: 3), poll);
  }

  Future<void> poll() async {
    try {
      final result = await pairing.exchange(offer!);
      if (!mounted) return;
      if (result == null) {
        schedule();
        return;
      }
      offer = null;
      widget.connected();
    } catch (e) {
      if (mounted) setState(() => error = 'This code is no longer available.');
    }
  }

  @override
  void dispose() {
    timer?.cancel();
    if (offer != null) unawaited(discard(offer!));
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Center(
    child: SingleChildScrollView(
      padding: const EdgeInsets.all(36),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          text('Connect this TV', 46, book: true),
          gap(22),
          text(
            'On your phone, open Settings → Devices → Connect TV.',
            22,
            align: TextAlign.center,
            color: muted,
          ),
          gap(30),
          if (error != null)
            Notice(error!, retry: start)
          else if (offer == null)
            const CircularProgressIndicator.adaptive()
          else
            SelectableText(
              offer!['code'] as String,
              style: type(54, bold: true, color: gold),
            ),
          if (widget.changeServer != null) ...[
            gap(26),
            action(
              'Change server',
              Icons.dns_outlined,
              widget.changeServer!,
              first: true,
            ),
          ],
        ],
      ),
    ),
  );
}

class DevicesPage extends StatefulWidget {
  const DevicesPage(this.api, {super.key});
  final Api api;
  @override
  State<DevicesPage> createState() => _DevicesPage();
}

class _DevicesPage extends State<DevicesPage> {
  late final service = Pairing(widget.api);
  late var list = service.devices();
  final field = TextEditingController();
  bool busy = false;
  void refresh() => setState(() {
    list = service.devices();
  });
  @override
  void dispose() {
    field.dispose();
    super.dispose();
  }

  Future<void> approve([Json? device]) async {
    if (busy) return;
    final code = field.text;
    setState(() => busy = true);
    try {
      final target = device ?? await service.review(code);
      if (!mounted) return;
      final label = device == null ? 'Connect' : 'Disconnect';
      final accepted = await showDialog<bool>(
        context: context,
        builder: (c) => AlertDialog(
          title: Text('$label ${target["name"]}?'),
          content: Text(
            device == null
                ? 'Anyone using this display will be able to access your reading account.'
                : 'This TV will need a new code to connect again.',
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(c, false),
              child: const Text('Cancel'),
            ),
            TextButton(
              onPressed: () => Navigator.pop(c, true),
              child: Text(label),
            ),
          ],
        ),
      );
      if (accepted != true || !mounted) return;
      final id = target['id'] as String;
      if (device == null) {
        await service.approve(id, code);
      } else {
        await service.revoke(id);
      }
      if (mounted) {
        field.clear();
        refresh();
      }
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) => Subpage(
    'Devices',
    Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 540),
        child: ListView(
          padding: const EdgeInsets.all(22),
          children: [
            text('Connect TV', 26, book: true),
            gap(16),
            TextField(
              controller: field,
              enabled: !busy,
              autocorrect: false,
              decoration: const InputDecoration(labelText: 'Code on your TV'),
              onSubmitted: (_) => approve(),
            ),
            gap(12),
            action('Review device', Icons.tv, approve, primary: true),
            gap(26),
            Pending(
              list,
              (devices) => Column(
                children: [
                  for (final d in devices)
                    ListTile(
                      leading: const Icon(Icons.tv),
                      title: Text(d['name'] as String),
                      trailing: TextButton(
                        onPressed: busy ? null : () => approve(d),
                        child: const Text('Disconnect'),
                      ),
                    ),
                ],
              ),
              retry: refresh,
            ),
          ],
        ),
      ),
    ),
  );
}
