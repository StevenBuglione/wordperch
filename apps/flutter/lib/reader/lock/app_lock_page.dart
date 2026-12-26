import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/app_lock.dart';
import '../../data/biometrics.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'password_pages.dart';
import 'scope.dart';

class AppLockRow extends StatelessWidget {
  const AppLockRow({super.key});

  static bool offered(BuildContext context) =>
      AppLockScope.of(context) != null &&
      MediaQuery.sizeOf(context).shortestSide < 600;

  @override
  Widget build(BuildContext context) {
    final keeper = AppLockScope.of(context)!;
    return ListenableBuilder(
      listenable: keeper,
      builder: (context, _) {
        final w = context.words;
        return SettingsItem(
          w.lockTitle,
          icon: Icons.lock_outline,
          value: keeper.on ? w.lockOn : w.lockOff,
          onTap: () => openPreference<void>(context, AppLockPage(keeper)),
        );
      },
    );
  }
}

class AppLockPage extends StatefulWidget {
  const AppLockPage(this.keeper, {super.key});
  final AppLockKeeper keeper;

  @override
  State<AppLockPage> createState() => _AppLockPage();
}

class _AppLockPage extends State<AppLockPage> {
  AppLockKeeper get keeper => widget.keeper;
  bool busy = false;

  @override
  void initState() {
    super.initState();
    unawaited(keeper.refreshBiometrics());
  }

  @override
  void dispose() {
    keeper.endTrust();
    super.dispose();
  }

  Future<bool> _trusted() async {
    if (keeper.trusted) return true;
    if (keeper.usesBiometrics &&
        await keeper.trustBiometrics(context.words.lockConfirmReason)) {
      return true;
    }
    if (!mounted || keeper.covered) return false;
    return await openPreference<bool>(context, ConfirmPasswordPage(keeper)) ==
        true;
  }

  Future<void> _change(Future<void> Function() work) async {
    if (busy) return;
    final failure = context.words.lockSaveFailed;
    setState(() => busy = true);
    try {
      if (await _trusted() && mounted && !keeper.covered) await work();
    } on Object catch (_) {
      if (mounted) toast(context, failure);
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> _turnOn() => _change(() async {
    final reason = context.words.lockConfirmReason;
    final chosen = await openPreference<bool>(
      context,
      ChoosePasswordPage(keeper.turnOn),
    );
    if (chosen != true || !mounted || keeper.kind == BiometricKind.none) return;
    await keeper.setBiometrics(true, reason);
  });

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: keeper,
    builder: (context, _) {
      final w = context.words;
      ValueChanged<bool>? change(ValueChanged<bool> run) => busy ? null : run;
      return PhoneSettingsPage(w.lockTitle, [
        PhoneGroup([
          PhoneToggle(
            w.lockTitle,
            keeper.on,
            change((on) => unawaited(on ? _turnOn() : _change(keeper.turnOff))),
          ),
        ], footer: displayOf(context).roomy ? w.wideLockIntro : w.lockIntro),
        if (keeper.on) ...[
          PhoneGroup([
            if (keeper.kind != BiometricKind.none)
              PhoneToggle(
                biometricLabel(w, keeper.kind),
                keeper.usesBiometrics,
                change(
                  (on) => unawaited(
                    _change(
                      () => keeper.setBiometrics(on, w.lockConfirmReason),
                    ),
                  ),
                ),
                subtitle: keeper.biometricsChanged
                    ? (displayOf(context).roomy
                          ? w.wideLockBiometricsChanged
                          : w.lockBiometricsChanged)
                    : null,
              ),
            PhoneToggle(
              w.lockAlways,
              keeper.always,
              change((on) => unawaited(_change(() => keeper.setAlways(on)))),
            ),
          ], footer: keeper.always ? w.lockAlwaysOn : w.lockAlwaysOff),
          PhoneGroup(
            [
              SettingsItem(
                w.lockChange,
                onTap: busy
                    ? null
                    : () => unawaited(
                        _change(
                          () => openPreference<bool>(
                            context,
                            ChoosePasswordPage(keeper.changePassword),
                          ),
                        ),
                      ),
              ),
            ],
            footer: displayOf(context).roomy
                ? w.wideLockChangeNote
                : w.lockChangeNote,
          ),
        ],
      ]);
    },
  );
}
