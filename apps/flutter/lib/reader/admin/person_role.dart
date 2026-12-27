import 'package:material_ui/material_ui.dart';

import '../../domain/person_role.dart';
import '../i18n/language.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import '../settings/phone_choice.dart';
import 'common.dart';
import 'decision.dart';

class PersonRoleChoice extends StatefulWidget {
  const PersonRoleChoice(this.api, this.reader, this.changed, {super.key});
  final Api api;
  final Json reader;
  final Future<void> Function() changed;
  @override
  State<PersonRoleChoice> createState() => _PersonRoleChoiceState();
}

class _PersonRoleChoiceState extends State<PersonRoleChoice> {
  bool busy = false;

  String get name => widget.reader['name'] as String;
  bool get isAdmin => widget.reader['role'] == 'admin';

  Future<void> change(bool toAdmin) async {
    final change = roleChange(isAdmin: isAdmin, toAdmin: toAdmin);
    if (busy || change == null) return;
    final sure = await switch (change) {
      RoleChange.give => ownerDecision(
        context,
        (w) => w.personRoleGiveAsk(name),
        (w) => '${w.readerTold(name)}\n\n${w.personRoleGiveNote}',
        (w) => w.personRoleGive,
        destructive: false,
      ),
      RoleChange.take => ownerDecision(
        context,
        (w) => w.personRoleTakeAsk(name),
        (w) => '${w.readerTold(name)}\n\n${w.personRoleTakeNote}',
        (w) => w.personRoleTake,
        destructive: true,
      ),
    };
    if (sure != true || !mounted) return;
    setState(() => busy = true);
    try {
      await widget.api.get(
        Operation.changeReaderRole,
        path: {'id': widget.reader['id'] as String},
        body: {'role': toAdmin ? 'admin' : 'reader'},
      );
      await widget.changed();
    } on Object catch (error) {
      if (mounted) toast(context, problem(error));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  String problem(Object error) {
    final w = context.words;
    return switch (error is ApiFailure ? roleProblem(error.code) : null) {
      RoleProblem.lastAdmin => w.personRoleLast,
      RoleProblem.noSignIn => w.personRoleNoSignIn(name),
      null => humanError(error),
    };
  }

  Future<void> choose(BuildContext context) async {
    final next = await pickPreference(
      context,
      (w) => (title: w.personRole, values: _roles(w), help: w.personRoleHelp),
      isAdmin,
      local: true,
    );
    if (mounted && next != null) await change(next);
  }

  static Map<bool, String> _roles(ReaderStrings w) => {
    false: w.personRoleReader,
    true: w.personRoleAdmin,
  };

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final roles = _roles(w);
    return Builder(
      builder: (row) => SettingsLine(
        w.personRole,
        value: roles[isAdmin],
        leading: const LiveTile(ServerPlace.person),
        menu: true,
        open: () => choose(row),
      ),
    );
  }
}
