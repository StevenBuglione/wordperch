import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/app_lock.dart';
import '../../domain/app_lock.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/haptics.dart';
import '../account_controls.dart';
import '../i18n/language.dart';
import '../phone_sign_in.dart';
import 'password_entry.dart';
import 'scope.dart';
import 'wait.dart';

String unsentSummary(ReaderStrings w, UnsentWork work) => [
  if (work.notes > 0)
    work.notes == 1 ? w.lockUnsentNote : w.lockUnsentNotes(work.notes),
  if (work.pages > 0)
    work.pages == 1 ? w.lockUnsentPage : w.lockUnsentPages(work.pages),
  if (work.chats > 0)
    work.chats == 1 ? w.lockUnsentChat : w.lockUnsentChats(work.chats),
  if (work.cards > 0)
    work.cards == 1 ? w.lockUnsentCard : w.lockUnsentCards(work.cards),
  if (work.places > 0)
    work.places == 1 ? w.lockUnsentPlace : w.lockUnsentPlaces(work.places),
].join(', ');

class LockScreen extends StatefulWidget {
  const LockScreen(this.keeper, this.startOver, {super.key});
  final AppLockKeeper keeper;
  final Future<void> Function() startOver;

  @override
  State<LockScreen> createState() => _LockScreen();
}

class _LockScreen extends State<LockScreen> with WidgetsBindingObserver {
  AppLockKeeper get keeper => widget.keeper;
  final entry = GlobalKey<PasswordEntryState>();
  late final wait = PasswordWait(keeper);
  bool typing = false, leaving = false;
  Retold? problemSaid;
  String? get problem => problemSaid?.call(shownWords);

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    keeper.addListener(offer);
    unawaited(wait.check());
    offer();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) offer();
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    keeper.removeListener(offer);
    wait.dispose();
    super.dispose();
  }

  void offer() {
    if (!keeper.offersBiometrics) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final state = WidgetsBinding.instance.lifecycleState;
      if (mounted &&
          !leaving &&
          keeper.offersBiometrics &&
          (state == null || state == AppLifecycleState.resumed)) {
        unawaited(biometrics());
      }
    });
    WidgetsBinding.instance.ensureVisualUpdate();
  }

  Future<void> biometrics() async {
    setState(() => problemSaid = null);
    await keeper.unlockWithBiometrics(context.words.lockOpenReason);
  }

  Future<void> open(String password) async {
    setState(() => problemSaid = null);
    final answer = await keeper.unlock(password);
    if (!mounted || answer == LockAnswer.opened) return;
    if (answer == LockAnswer.wrong) Haptics.warning();
    entry.currentState?.clear();
    await wait.check();
    if (!mounted) return;
    setState(
      () => problemSaid = (w) => switch (answer) {
        LockAnswer.wrong => w.lockWrong,
        LockAnswer.unavailable => w.lockFailed,
        _ => null,
      },
    );
  }

  Future<void> forgot() async {
    final w = context.words;
    UnsentWork? unsent;
    try {
      unsent = UnsentWork.count(await keeper.device.unsent());
    } on Object catch (_) {}
    if (!mounted) return;
    final warning = unsent == null
        ? w.lockForgotUnknown
        : unsent.isEmpty
        ? null
        : w.lockForgotUnsent(unsentSummary(w, unsent));
    if (!await confirmChange(
          context,
          (w) => displayOf(context).roomy
              ? w.wideLockForgotTitle
              : w.lockForgotTitle,
          (w) => [
            ?warning,
            (displayOf(context).roomy
                ? w.wideLockForgotBody
                : w.lockForgotBody),
          ].join('\n\n'),
          (w) => w.lockSignOut,
        ) ||
        !mounted) {
      return;
    }
    setState(() {
      leaving = true;
      problemSaid = null;
    });
    try {
      await widget.startOver();
    } on Object catch (_) {
      if (!mounted) return;
      setState(
        () => problemSaid = (w) => displayOf(context).roomy
            ? w.wideLockSignOutFailed
            : w.lockSignOutFailed,
      );
    } finally {
      if (mounted) setState(() => leaving = false);
    }
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    body: SafeArea(
      child: ListenableBuilder(
        listenable: Listenable.merge([keeper, wait]),
        builder: (context, _) {
          final w = context.words;
          if (leaving) return _leaving(w);
          if (keeper.trouble case final trouble?) return _trouble(w, trouble);
          if (keeper.usesBiometrics && !typing) return _choice(w);
          return PasswordEntry(
            key: entry,
            code: keeper.takesCode,
            heading: _heading(w.lockEnter),
            submit: w.lockOpen,
            message: wait.blocked
                ? waitLabel(w, wait.left)
                : problem ??
                      (keeper.biometricsChanged
                          ? (displayOf(context).roomy
                                ? w.wideLockBiometricsChangedPrompt
                                : w.lockBiometricsChangedPrompt)
                          : null),
            semanticMessage: wait.blocked ? waitLabel(w, wait.spoken) : null,
            busy: keeper.checking,
            blocked: wait.blocked,
            entered: (v) => unawaited(open(v)),
            links: [
              if (keeper.usesBiometrics)
                LockLink(
                  biometricLabel(w, keeper.kind),
                  keeper.checking
                      ? null
                      : () {
                          setState(() => typing = false);
                          unawaited(biometrics());
                        },
                ),
              LockLink(
                w.lockForgot,
                keeper.checking ? null : () => unawaited(forgot()),
              ),
            ],
          );
        },
      ),
    ),
  );

  Widget _heading(String title, {String? detail}) =>
      LockHeading(title, detail: detail, mark: true);

  Widget _page(Widget heading, List<Widget> actions) => LayoutBuilder(
    builder: (context, bounds) => SingleChildScrollView(
      padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 16),
      child: ConstrainedBox(
        constraints: BoxConstraints(
          minHeight: (bounds.maxHeight - 32).clamp(0, double.infinity),
        ),
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 410),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [heading, gap(36), ...actions],
            ),
          ),
        ),
      ),
    ),
  );

  Widget _choice(ReaderStrings w) => _page(_heading(w.lockLocked), [
    PhoneSignInButton(
      busy: false,
      submit: () => unawaited(biometrics()),
      label: biometricLabel(w, keeper.kind),
    ),
    gap(10),
    LockLink(w.lockUsePassword, () => setState(() => typing = true)),
  ]);

  Widget _trouble(ReaderStrings w, LockTrouble trouble) {
    final unreadable = trouble == LockTrouble.unreadable;
    return _page(
      _heading(
        w.lockLocked,
        detail: problem ?? (unreadable ? w.lockUnreadable : w.lockDamaged),
      ),
      [
        if (unreadable)
          PhoneSignInButton(
            busy: false,
            submit: () => unawaited(keeper.load()),
            label: w.commonTryAgain,
          )
        else
          PhoneSignInButton(
            busy: false,
            submit: () => unawaited(forgot()),
            label: w.lockSignInAgain,
          ),
        if (unreadable) ...[
          gap(10),
          LockLink(w.lockSignInAgain, () => unawaited(forgot())),
        ],
      ],
    );
  }

  Widget _leaving(ReaderStrings w) => Center(
    child: CircularProgressIndicator.adaptive(semanticsLabel: w.lockSigningOut),
  );
}
