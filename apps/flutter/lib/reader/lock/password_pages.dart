import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/app_lock.dart';
import '../../domain/app_lock.dart';
import '../../ui/haptics.dart';
import '../../ui/leave_page.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import 'password_entry.dart';
import 'wait.dart';

class ChoosePasswordPage extends StatefulWidget {
  const ChoosePasswordPage(this.save, {super.key});
  final Future<void> Function(String password) save;

  @override
  State<ChoosePasswordPage> createState() => _ChoosePasswordPage();
}

class _ChoosePasswordPage extends State<ChoosePasswordPage> {
  bool code = true, busy = false;
  String? first, problem;
  int step = 0;

  void _restart({bool? code, String? problem}) => setState(() {
    this.code = code ?? this.code;
    this.problem = problem;
    first = null;
    step++;
  });

  Future<void> _entered(String password) async {
    final w = context.words;
    if (!allowedPassword(password)) {
      setState(() => problem = w.lockShort);
      return;
    }
    if (first == null) {
      setState(() {
        first = password;
        problem = null;
        step++;
      });
      return;
    }
    if (first != password) return _restart(problem: w.lockDifferent);
    setState(() {
      busy = true;
      problem = null;
    });
    try {
      await widget.save(password);
      if (mounted) leavePage(context, true);
    } on Object catch (_) {
      if (mounted) {
        busy = false;
        _restart(problem: w.lockSaveFailed);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words, repeating = first != null;
    return PopScope(
      canPop: !busy,
      child: PreferencePage.flowing(
        w.lockTitle,
        (context) => PasswordEntry(
          key: ValueKey(step),
          code: code,
          heading: LockHeading(
            repeating ? w.lockRepeat : w.lockChoose,
            detail: repeating
                ? null
                : code
                ? w.lockChooseCode
                : w.lockChooseLonger,
          ),
          submit: repeating ? w.commonSave : w.lockContinue,
          message: problem,
          busy: busy,
          entered: (v) => unawaited(_entered(v)),
          links: [
            if (!repeating)
              LockLink(
                code ? w.lockUseLonger : w.lockUseCode,
                () => _restart(code: !code),
              ),
          ],
        ),
      ),
    );
  }
}

class ConfirmPasswordPage extends StatefulWidget {
  const ConfirmPasswordPage(this.keeper, {super.key});
  final AppLockKeeper keeper;

  @override
  State<ConfirmPasswordPage> createState() => _ConfirmPasswordPage();
}

class _ConfirmPasswordPage extends State<ConfirmPasswordPage> {
  AppLockKeeper get keeper => widget.keeper;
  final entry = GlobalKey<PasswordEntryState>();
  late final wait = PasswordWait(keeper);
  String? problem;

  @override
  void initState() {
    super.initState();
    unawaited(wait.check());
  }

  @override
  void dispose() {
    wait.dispose();
    super.dispose();
  }

  Future<void> _entered(String password) async {
    final w = context.words;
    setState(() => problem = null);
    final answer = await keeper.trustPassword(password);
    if (!mounted) return;
    if (keeper.trusted) return leavePage(context, true);
    if (answer == LockAnswer.wrong) Haptics.warning();
    entry.currentState?.clear();
    await wait.check();
    if (!mounted) return;
    setState(
      () => problem = switch (answer) {
        LockAnswer.wrong => w.lockWrong,
        LockAnswer.unavailable => w.lockFailed,
        _ => null,
      },
    );
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([keeper, wait]),
    builder: (context, _) {
      final w = context.words;
      return PreferencePage.flowing(
        w.lockTitle,
        (context) => PasswordEntry(
          key: entry,
          code: keeper.takesCode,
          heading: LockHeading(w.lockEnter),
          submit: w.lockContinue,
          message: wait.blocked ? waitLabel(w, wait.left) : problem,
          semanticMessage: wait.blocked ? waitLabel(w, wait.spoken) : null,
          busy: keeper.checking,
          blocked: wait.blocked,
          entered: (v) => unawaited(_entered(v)),
        ),
      );
    },
  );
}
