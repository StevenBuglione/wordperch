import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../phone_sign_in.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';

class SetupStepPage extends StatelessWidget {
  const SetupStepPage({
    required this.title,
    required this.children,
    this.about,
    this.bar = '',
    this.problem,
    this.busy = false,
    this.primary,
    this.onPrimary,
    this.secondary,
    this.onSecondary,
    this.back,
    super.key,
  });
  final String title, bar;
  final String? about, problem, primary, secondary;
  final List<Widget> children;
  final bool busy;
  final VoidCallback? onPrimary, onSecondary, back;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Scaffold(
      backgroundColor: preferenceBackground(context),
      body: SafeArea(
        bottom: false,
        child: Column(
          children: [
            SettingsHeading(
              bar,
              leading: back == null
                  ? const SizedBox(width: 44)
                  : IgnorePointer(
                      ignoring: busy,
                      child: circle(
                        context.words.commonBack,
                        Icons.arrow_back_ios_new,
                        back!,
                      ),
                    ),
            ),
            Expanded(
              child: CustomScrollView(
                keyboardDismissBehavior:
                    ScrollViewKeyboardDismissBehavior.onDrag,
                slivers: [
                  SliverFillRemaining(
                    hasScrollBody: false,
                    child: Center(
                      child: ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 520),
                        child: Padding(
                          padding: EdgeInsets.fromLTRB(
                            16,
                            displayOf(context).short ? 4 : 12,
                            16,
                            16 + MediaQuery.paddingOf(context).bottom,
                          ),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              _heading(context, tone),
                              ...children,
                              if (problem case final message?)
                                _Problem(message),
                              const Spacer(),
                              if (primary case final label?)
                                _primary(context, label),
                              if (secondary case final label?)
                                _secondary(tone, label),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _heading(BuildContext context, Tones tone) => Padding(
    padding: const EdgeInsets.fromLTRB(20, 0, 20, 24),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: text(
            title,
            32,
            weight: FontWeight.w700,
            tracking: -1,
            height: 1.13,
          ),
        ),
        if (about case final line?) ...[
          gap(10),
          text(
            line,
            PhoneType.row,
            tracking: -.12,
            height: 1.35,
            color: tone.secondary,
          ),
        ],
      ],
    ),
  );

  Widget _primary(BuildContext context, String label) {
    final run = onPrimary;
    if (run != null || busy) {
      return PhoneSignInButton(busy: busy, submit: run ?? () {}, label: label);
    }
    return Semantics(
      button: true,
      enabled: false,
      label: label,
      excludeSemantics: true,
      child: DecoratedBox(
        decoration: pane(fill: Tones.of(context).control),
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 13, horizontal: 16),
          child: text(
            label,
            19,
            height: 1.2,
            tracking: -.28,
            weight: FontWeight.w600,
            align: TextAlign.center,
            color: Tones.of(context).secondary,
          ),
        ),
      ),
    );
  }

  Widget _secondary(Tones tone, String label) => Padding(
    padding: const EdgeInsets.only(top: 6),
    child: TextButton(
      onPressed: busy ? null : onSecondary,
      style: TextButton.styleFrom(
        minimumSize: const Size(88, 48),
        splashFactory: NoSplash.splashFactory,
        foregroundColor: tone.accent,
        textStyle: type(17, weight: FontWeight.w500),
      ),
      child: Text(label, textAlign: TextAlign.center),
    ),
  );
}

class _Problem extends StatelessWidget {
  const _Problem(this.message);
  final String message;
  @override
  Widget build(BuildContext context) => Semantics(
    liveRegion: true,
    child: Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 18, 20),
      child: text(message, 16, height: 1.3, color: Tones.of(context).notice),
    ),
  );
}
