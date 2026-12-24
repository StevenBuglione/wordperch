import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../perch/look.dart';
import '../perch/pieces.dart';
import '../perch/still.dart';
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
    final perched = PerchLook.on(context);
    final page = _page(context, perched);
    if (!perched) return page;
    final theme = Theme.of(context);
    return Theme(
      data: theme.copyWith(
        textTheme: theme.textTheme.copyWith(
          bodyLarge: type(
            17,
            tracking: -.2,
            height: 1.3,
            color: perchPalette(context).ink,
          ),
        ),
      ),
      child: page,
    );
  }

  Widget _page(BuildContext context, bool perched) {
    final tone = Tones.of(context);
    final safe = MediaQuery.paddingOf(context);
    final wide = MediaQuery.sizeOf(context).width - safe.horizontal;
    final side = perched ? math.max(20.0, (wide - 410) / 2) : 16.0;
    return Scaffold(
      backgroundColor: perched
          ? perchPalette(context).ground
          : preferenceBackground(context),
      body: UnderHeading(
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
        CustomScrollView(
          keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
          slivers: [
            const SliverToBoxAdapter(child: HeadingRoom()),
            SliverFillRemaining(
              hasScrollBody: false,
              child: Center(
                child: ConstrainedBox(
                  constraints: BoxConstraints(
                    maxWidth: perched ? double.infinity : 520,
                  ),
                  child: Padding(
                    padding: EdgeInsets.fromLTRB(
                      side,
                      displayOf(context).short || perched ? 4 : 12,
                      side,
                      16 + MediaQuery.paddingOf(context).bottom,
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: perched
                          ? _perched(context)
                          : [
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
    );
  }

  List<Widget> _perched(BuildContext context) => [
    PerchHeading(
      title,
      about,
      typing: MediaQuery.viewInsetsOf(context).bottom > 0,
    ),
    gap(22),
    ...children,
    if (problem case final message?)
      Padding(
        padding: const EdgeInsets.fromLTRB(4, 0, 4, 14),
        child: PerchMessage(message, wrong: true),
      ),
    if (primary case final label?)
      PerchButton(
        label,
        busy ? null : onPrimary,
        icon: busy
            ? SizedBox.square(
                dimension: 18,
                child: CircularProgressIndicator.adaptive(
                  strokeWidth: 2,
                  valueColor: AlwaysStoppedAnimation(
                    perchPalette(context).buttonInk,
                  ),
                ),
              )
            : null,
      ),
    const Spacer(),
    if (secondary case final label?)
      Padding(
        padding: const EdgeInsets.only(top: 14),
        child: Center(child: PerchLink(label, busy ? null : onSecondary)),
      ),
  ];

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
            phone: PhoneText.page,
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
            phone: PhoneText.body,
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
      child: text(
        message,
        16,
        height: 1.3,
        color: Tones.of(context).notice,
        phone: PhoneText.body,
      ),
    ),
  );
}
