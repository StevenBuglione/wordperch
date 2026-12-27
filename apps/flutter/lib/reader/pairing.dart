import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/pairing.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'admin/decision.dart';
import 'components.dart';
import 'devices/phone_devices.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'remote_screen.dart';
import 'settings/pane.dart';

class DevicesPage extends StatefulWidget implements BroadSettings {
  const DevicesPage(this.session, {super.key, this.initialCode});
  final LibrarySession session;
  final String? initialCode;
  @override
  bool get broad => true;
  @override
  State<DevicesPage> createState() => _DevicesPage();
}

class _DevicesPage extends State<DevicesPage> {
  late final service = Pairing(widget.session.api);
  late Future<List<Json>> list = displayOf(context).mobile
      ? Future.value(const [])
      : service.devices();
  final field = TextEditingController();
  bool busy = false;
  @override
  void initState() {
    super.initState();
    if (widget.initialCode case final code?) {
      field.text = code;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && !displayOf(context).mobile) unawaited(approve());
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
      final words = context.words;
      final label = device == null
          ? words.connectApprove
          : words.settingsDisconnect;
      final accepted = await ownerDecision(
        context,
        device == null
            ? words.connectApproveNamed(target['name'])
            : words.settingsDisconnectTitle(target['name']),
        device == null
            ? context.words.clientThisTVWillBeAbleToShow
            : context.words.clientThisTVWillNeedANewCode,
        label,
        destructive: device != null,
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
  Widget build(BuildContext context) {
    if (displayOf(context).mobile) {
      return PhoneDevices(widget.session, initialCode: widget.initialCode);
    }
    final w = context.words;
    final input = TextField(
      controller: field,
      enabled: !busy,
      autocorrect: false,
      decoration: InputDecoration(labelText: w.clientCodeOnYourTV),
      onSubmitted: (_) => approve(),
    );
    final linked = Pending(list, (devices) {
      final rows = <Widget>[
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
              style: TextButton.styleFrom(
                visualDensity: VisualDensity.standard,
                minimumSize: const Size(44, 44),
              ),
              onPressed: busy ? null : () => approve(d),
              child: Text(context.words.settingsDisconnect),
            ),
          ),
      ];
      return Column(children: rows);
    }, retry: refresh);
    return Subpage(
      w.settingsSectionDevices,
      Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 540),
          child: ListView(
            padding: const EdgeInsets.all(22),
            children: [
              text(
                w.clientConnectTV,
                26,
                label: true,
                phone: PhoneText.heading,
              ),
              gap(16),
              input,
              gap(12),
              action(w.clientReviewDevice, Icons.tv, approve, primary: true),
              gap(26),
              linked,
            ],
          ),
        ),
      ),
    );
  }
}
