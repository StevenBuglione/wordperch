import 'package:material_ui/material_ui.dart';

import '../../data/ai_accounts.dart';
import '../../data/api/models.g.dart' as wire;
import '../components.dart';
import '../i18n/language.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'sign_in.dart';

Iterable<Widget> leftAccess(
  AiAccounts remote,
  AccountList list,
  Future<void> Function() refresh, {
  String? only,
}) => list.unresolved
    .where((left) => only == null || left.provider == only)
    .map(
      (left) => LeftAccess(
        left,
        settle: () async {
          await remote.settle(left.provider);
          await refresh();
        },
        key: ValueKey('left-access-${left.provider}'),
      ),
    );

class LeftAccess extends StatefulWidget {
  const LeftAccess(this.left, {required this.settle, super.key});
  final wire.AiUnresolved left;
  final Future<void> Function() settle;
  @override
  State<LeftAccess> createState() => _LeftAccessState();
}

class _LeftAccessState extends State<LeftAccess> {
  bool settling = false;

  Future<void> _settle() async {
    setState(() => settling = true);
    try {
      await widget.settle();
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => settling = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final left = widget.left;
    final page = securePage(left.page);
    final place = page?.host ?? left.label;
    final title = w.aiAccessCheck(left.label);
    final note = left.held
        ? w.aiAccessHeldNote(left.label, place)
        : w.aiAccessUnsureNote(left.label, place);
    final mobile = displayOf(context).mobile;
    final rows = [
      if (mobile)
        PhoneRow(title, subtitle: note)
      else
        ListTile(title: Text(title), subtitle: Text(note)),
      if (page != null)
        SettingsItem(
          w.connectManageAt(place),
          action: SettingAction.perform,
          onTap: () => openProvider(context, page),
        ),
      SettingsItem(
        w.aiAccessChecked,
        action: SettingAction.perform,
        onTap: settling ? null : _settle,
      ),
    ];
    return mobile
        ? PhoneGroup(rows)
        : Padding(
            padding: const EdgeInsets.only(bottom: 12),
            child: Column(children: rows),
          );
  }
}
