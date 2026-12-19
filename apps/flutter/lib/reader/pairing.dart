import 'dart:async';

import 'package:flutter/material.dart';

import '../data/api.dart';
import '../data/pairing.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'remote_screen.dart';

class DevicesPage extends StatefulWidget {
  const DevicesPage(this.session, {super.key, this.initialCode});
  final LibrarySession session;
  final String? initialCode;
  @override
  State<DevicesPage> createState() => _DevicesPage();
}

class _DevicesPage extends State<DevicesPage> {
  late final service = Pairing(widget.session.api);
  late Future<List<Json>> list = service.devices();
  final field = TextEditingController();
  bool busy = false;
  @override
  void initState() {
    super.initState();
    if (widget.initialCode case final code?) {
      field.text = code;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) unawaited(approve());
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
                ? context.words.clientThisTVWillBeAbleToShow
                : context.words.clientThisTVWillNeedANewCode,
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(c, false),
              child: Text(context.words.commonCancel),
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
    } on Object catch (e) {
      if (mounted) {
        toast(
          context,
          e is ApiFailure && e.status == 404
              ? context.words.clientNoTVIsWaitingWithThatCode
              : humanError(e),
        );
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) => Subpage(
    context.words.settingsSectionDevices,
    Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 540),
        child: ListView(
          padding: const EdgeInsets.all(22),
          children: [
            text(context.words.clientConnectTV, 26, book: true),
            gap(16),
            TextField(
              controller: field,
              enabled: !busy,
              autocorrect: false,
              decoration: InputDecoration(
                labelText: context.words.clientCodeOnYourTV,
              ),
              onSubmitted: (_) => approve(),
            ),
            gap(12),
            action(
              context.words.clientReviewDevice,
              Icons.tv,
              approve,
              primary: true,
            ),
            gap(26),
            Pending(
              list,
              (devices) => Column(
                children: [
                  for (final d in devices)
                    ListTile(
                      leading: const WpGlyph(Icons.tv),
                      title: Text(d['name'] as String),
                      subtitle: Text(context.words.settingsRemote),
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
                        child: Text(context.words.settingsDisconnect),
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
