import 'library_session.dart';
import 'remote_screen.dart';
import 'package:flutter/material.dart';
import '../data/api.dart';
import '../data/pairing.dart';
import '../kit.dart';
import 'components.dart';

class DevicesPage extends StatefulWidget {
  const DevicesPage(this.session, {super.key, this.initialCode});
  final LibrarySession session;
  final String? initialCode;
  @override
  State<DevicesPage> createState() => _DevicesPage();
}

class _DevicesPage extends State<DevicesPage> {
  late final service = Pairing(widget.session.api);
  late var list = service.devices();
  final field = TextEditingController();
  bool busy = false;
  @override
  void initState() {
    super.initState();
    if (widget.initialCode case final code?) {
      field.text = code;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) approve();
      });
    }
  }

  void refresh() => setState(() {
    list = service.devices();
  });
  @override
  void dispose() {
    field.dispose();
    super.dispose();
  }

  Future<void> approve([Json? device]) async {
    if (busy || device == null && field.text.trim().length < 4) return;
    final code = field.text;
    setState(() => busy = true);
    try {
      final target = device ?? await service.review(code);
      if (!mounted) return;
      final label = device == null ? 'Approve' : 'Disconnect';
      final accepted = await showDialog<bool>(
        context: context,
        builder: (c) => AlertDialog(
          title: Text('$label ${target["name"]}?'),
          content: Text(
            device == null
                ? 'This TV will be able to show your library and reading position.'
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
      if (mounted) {
        toast(
          context,
          e is ApiFailure && e.status == 404
              ? 'No TV is waiting with that code. Check the code on your TV.'
              : humanError(e),
        );
      }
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
                      subtitle: const Text('Remote'),
                      onTap: busy
                          ? null
                          : () => showRemote(
                              context,
                              widget.session,
                              d['id'] as String,
                              d['name'] as String,
                            ),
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
