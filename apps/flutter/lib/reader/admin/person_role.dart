import 'package:material_ui/material_ui.dart';

import '../../domain/person_role.dart';
import '../i18n/language.dart';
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
    final w = context.words;
    final sure = await switch (change) {
      RoleChange.give => ownerDecision(
        context,
        w.personRoleGiveAsk(name),
        '${w.readerTold(name)}\n\n${w.personRoleGiveNote}',
        w.personRoleGive,
        destructive: false,
      ),
      RoleChange.take => ownerDecision(
        context,
        w.personRoleTakeAsk(name),
        '${w.readerTold(name)}\n\n${w.personRoleTakeNote}',
        w.personRoleTake,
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

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return PhoneChoice<bool>(
      w.personRole,
      {false: w.personRoleReader, true: w.personRoleAdmin},
      isAdmin,
      change,
      help: w.personRoleHelp,
    );
  }
}
