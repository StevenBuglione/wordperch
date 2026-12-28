import 'package:material_ui/material_ui.dart';

import '../../ui/heard_focus.dart';
import '../../ui/row_ring.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'agent_program.dart';
import 'common.dart';

class ProgramTones {
  ProgramTones(BuildContext context) : this._(Tones.of(context));
  ProgramTones._(Tones tones)
    : good = tones == Tones.paper
          ? const Color(0xff1f7a35)
          : const Color(0xff30d158),
      bad = tones.danger,
      warn = tones == Tones.paper ? const Color(0xff8f5300) : tones.notice;
  final Color good, bad, warn;
}

class ProgramRow extends StatelessWidget {
  const ProgramRow(
    this.program, {
    required this.open,
    required this.start,
    required this.stop,
    this.live = false,
    super.key,
  });
  final AgentProgram program;
  final VoidCallback open, start, stop;
  final bool live;

  Widget? _button(BuildContext context) {
    final w = context.words;
    final (label, run) = switch (program.stage) {
      _ when program.canStop => (w.commonCancel, stop),
      ProgramStage.missing => (w.adminProgramInstall, start),
      ProgramStage.update => (w.adminUpdate, start),
      ProgramStage.failed => (w.commonTryAgain, start),
      _ => (null, null),
    };
    if (label == null) return null;
    return Semantics(
      container: true,
      label: '$label, ${program.name}',
      button: true,

      onTap: run,
      child: HeardFocus(child: _Capsule(label, run!)),
    );
  }

  Widget _heading(BuildContext context) {
    final w = context.words;
    return Semantics(
      container: true,
      button: true,
      liveRegion: live,
      excludeSemantics: true,
      label: [
        program.name,
        program.use(w),
        program.state(w),
        if (program.stage == ProgramStage.installed) program.installed,
        if (program.stage == ProgramStage.failed) program.failure,
      ].nonNulls.join(', '),
      onTap: open,
      child: Padding(
        padding: const EdgeInsets.only(bottom: 7),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text(
              program.name,
              PhoneType.row,
              weight: FontWeight.w600,
              tracking: -.12,
            ),
            const SizedBox(height: 1),
            text(program.use(w), PhoneType.detail, color: muted, tracking: -.1),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final below = MediaQuery.textScalerOf(context).scale(10) > 13;
    final button = _button(context);
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: RowRing(
        (focused) => InkWell(
          onFocusChange: focused,
          onTap: open,
          excludeFromSemantics: true,
          splashFactory: NoSplash.splashFactory,
          highlightColor: tones.ink.withValues(alpha: .1),
          child: Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(18, 14, 18, 14),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Padding(
                  padding: const EdgeInsets.only(top: 4),
                  child: PreferenceIcon('intelligence', switch (program.id) {
                    'claude' => Icons.auto_awesome,
                    'codex' => Icons.chat_bubble_outline,
                    'opencode' => Icons.link,
                    _ => Icons.extension_outlined,
                  }),
                ),
                const SizedBox(width: 14),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Expanded(child: _heading(context)),
                          if (button == null)
                            const _Forward()
                          else if (!below)
                            Padding(
                              padding: const EdgeInsetsDirectional.only(
                                start: 10,
                              ),
                              child: button,
                            ),
                        ],
                      ),
                      ExcludeSemantics(child: ProgramStatus(program)),
                      if (program.stage.busy) ProgramProgress(program),
                      if (below && button != null)
                        Padding(
                          padding: const EdgeInsets.only(top: 10),
                          child: Align(
                            alignment: AlignmentDirectional.centerStart,
                            child: button,
                          ),
                        ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _Forward extends StatelessWidget {
  const _Forward();

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Padding(
      padding: const EdgeInsetsDirectional.only(start: 8, top: 12),
      child: ExcludeSemantics(
        child: WpGlyph(
          Icons.arrow_forward_ios_rounded,
          size: 18,
          color: tones.ink.withValues(
            alpha: tones == Tones.contrast ? .85 : .33,
          ),
        ),
      ),
    );
  }
}

class _Capsule extends StatelessWidget {
  const _Capsule(this.label, this.run);
  final String label;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return TextButton(
      onPressed: run,
      style: TextButton.styleFrom(
        backgroundColor: tones.surface(context),
        foregroundColor: tones.accent,
        shape: const StadiumBorder(),
        alignment: Alignment.center,
        minimumSize: const Size(74, 34),
        visualDensity: VisualDensity.standard,
        tapTargetSize: MaterialTapTargetSize.padded,
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
        textStyle: type(15, weight: FontWeight.w600, tracking: -.1),
      ),
      child: Text(label),
    );
  }
}

class ProgramStatus extends StatelessWidget {
  const ProgramStatus(this.program, {super.key});
  final AgentProgram program;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    final colors = ProgramTones(context);
    final (IconData? icon, Color color) = switch (program.stage) {
      ProgramStage.installed => (Icons.check_circle, colors.good),
      ProgramStage.failed => (Icons.error, colors.bad),
      ProgramStage.needsPodman => (Icons.error, colors.warn),
      ProgramStage.update => (Icons.arrow_circle_up, tones.accent),
      _ => (null, tones.secondary),
    };
    final percent = program.fraction;
    final detail = switch (program.stage) {
      ProgramStage.installed => program.installed,
      ProgramStage.update => program.newest,
      ProgramStage.downloading => [
        if (percent != null) w.readerPercent((percent * 100).floor()),
        ?program.amount(w),
      ].join(' · '),
      _ => null,
    };
    final note = switch (program.stage) {
      ProgramStage.failed => program.failure,
      ProgramStage.update =>
        program.check?['outcome'] == 'waiting_for_idle'
            ? w.adminProgramIdle
            : null,
      _ => null,
    };
    final style = type(PhoneType.detail, tracking: -.1);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text.rich(
          TextSpan(
            children: [
              if (icon != null)
                WidgetSpan(
                  alignment: PlaceholderAlignment.middle,
                  child: Padding(
                    padding: const EdgeInsetsDirectional.only(end: 5),
                    child: WpGlyph(icon, size: 17, color: color),
                  ),
                ),
              TextSpan(
                text: program.state(w),
                style: style.copyWith(
                  color: color,
                  fontWeight: FontWeight.w600,
                  fontVariations: type(
                    PhoneType.detail,
                    bold: true,
                  ).fontVariations,
                ),
              ),
              if (detail != null && detail.isNotEmpty)
                TextSpan(
                  text: '  $detail',
                  style: style.copyWith(
                    color: tones.secondary,
                    fontFeatures: const [FontFeature.tabularFigures()],
                  ),
                ),
            ],
          ),
        ),
        if (note != null)
          Padding(
            padding: const EdgeInsets.only(top: 3),
            child: text(note, PhoneType.detail, color: muted, tracking: -.1),
          ),
      ],
    );
  }
}

class ProgramProgress extends StatefulWidget {
  const ProgramProgress(this.program, {super.key});
  final AgentProgram program;

  @override
  State<ProgramProgress> createState() => _ProgramProgressState();
}

class _ProgramProgressState extends State<ProgramProgress> {
  double reached = 0;

  @override
  void initState() {
    super.initState();
    reached = widget.program.fraction ?? 0;
  }

  @override
  void didUpdateWidget(ProgramProgress old) {
    super.didUpdateWidget(old);
    final next = widget.program.fraction ?? 0;
    if (next > reached) reached = next;
  }

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final measured = widget.program.fraction != null;
    final still = MediaQuery.disableAnimationsOf(context);
    final waiting = widget.program.stage == ProgramStage.waiting;
    Widget bar(double? value, Color color) => LinearProgressIndicator(
      value: value,
      minHeight: 5,
      color: color,
      backgroundColor: tones.surface(context),
      borderRadius: BorderRadius.circular(3),
      semanticsLabel:
          '${widget.program.name}, ${context.words.adminProgramDownloading}',
      semanticsValue: value == null
          ? null
          : context.words.readerPercent((value * 100).floor()),
    );
    final Widget child;
    if (measured) {
      child = TweenAnimationBuilder<double>(
        tween: Tween(end: reached),
        duration: motion(context, 900),
        builder: (_, value, _) => bar(value, tones.accent),
      );
    } else if (waiting) {
      child = ExcludeSemantics(child: bar(0, tones.accent));
    } else {
      child = ExcludeSemantics(
        child: still
            ? bar(1, tones.accent.withValues(alpha: .45))
            : bar(null, tones.accent),
      );
    }
    return Padding(padding: const EdgeInsets.only(top: 9), child: child);
  }
}
