import 'package:material_ui/material_ui.dart';

import '../../domain/marketplace.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../admin/agent_program_row.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';

String stepName(ReaderStrings w, MarketplaceStepName step) => switch (step) {
  MarketplaceStepName.plugin => w.marketStepPlugin,
  MarketplaceStepName.download => w.marketStepDownload,
  MarketplaceStepName.prepare => w.marketStepPrepare,
  MarketplaceStepName.check => w.marketStepCheck,
  MarketplaceStepName.signIn => w.marketStepSignIn,
};

String progressTitle(ReaderStrings w, MarketplaceProgress progress) {
  final current = progress.current;
  if (current == null) return w.marketInstalling;
  if (current.state == MarketplaceStepState.stopped) {
    return w.marketInstallStopped;
  }
  if (!progress.downloading) return stepName(w, current.step);
  return switch ((progress.received, progress.total)) {
    (final int got, final int all) => w.marketDownloadingOf(
      w.figures(megabytes(got)),
      w.figures(megabytes(all)),
    ),
    (final int got, null) when got > 0 => w.marketDownloading(
      w.figures(megabytes(got)),
    ),
    _ => w.marketDownloadStarting,
  };
}

class ProgressLine extends StatelessWidget {
  const ProgressLine(this.progress, this.name, {super.key});
  final MarketplaceProgress progress;
  final String name;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final measured = progress.fraction;
    final still = MediaQuery.disableAnimationsOf(context);
    final value = measured ?? (still ? 1.0 : null);
    final bar = LinearProgressIndicator(
      value: value,
      minHeight: 6,
      color: measured == null && still
          ? tones.accent.withValues(alpha: .45)
          : tones.accent,
      backgroundColor: tones.surface(context),
      borderRadius: BorderRadius.circular(3),
      semanticsLabel: name,
      semanticsValue: measured == null
          ? null
          : context.words.readerChapterShare((measured * 100).floor()),
    );
    return measured == null ? ExcludeSemantics(child: bar) : bar;
  }
}

class InstallProgress extends StatelessWidget {
  const InstallProgress(this.item, this.progress, {super.key});
  final MarketplaceItem item;
  final MarketplaceProgress progress;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final stopped = progress.current?.state == MarketplaceStepState.stopped;
    final problem = progress.problem ?? item.problem;
    return Material(
      color: preferenceSurface(context),
      borderRadius: BorderRadius.circular(24),
      child: Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(20, 18, 20, 12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Semantics(
              liveRegion: !progress.downloading,
              child: text(
                progressTitle(w, progress),
                PhoneType.emphasis,
                weight: FontWeight.w600,
                tracking: -.2,
              ),
            ),
            if (stopped && problem != null)
              Padding(
                padding: const EdgeInsets.only(top: 6),
                child: text(problem, PhoneType.row, color: muted),
              ),
            if (!stopped)
              Padding(
                padding: const EdgeInsets.only(top: 14),
                child: ProgressLine(progress, item.name_),
              ),
            const SizedBox(height: 12),
            for (final (i, step) in progress.steps.indexed)
              if (!item.isUpdating || step.step != MarketplaceStepName.signIn)
                _Step(i + 1, step),
          ],
        ),
      ),
    );
  }
}

class _Step extends StatelessWidget {
  const _Step(this.number, this.step);
  final int number;
  final MarketplaceStep step;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    final colors = ProgramTones(context);
    final waiting = step.state == MarketplaceStepState.waiting;
    final now = step.state == MarketplaceStepState.now;
    final name = stepName(w, step.step);
    final spoken = switch (step.state) {
      MarketplaceStepState.waiting => w.marketStepWaiting,
      MarketplaceStepState.now => w.marketStepNow,
      MarketplaceStepState.done => w.marketStepDone,
      MarketplaceStepState.stopped => w.marketStopped,
    };
    final Widget badge = switch (step.state) {
      MarketplaceStepState.done => WpGlyph(
        Icons.check_circle,
        size: 26,
        color: colors.good,
      ),
      MarketplaceStepState.stopped => WpGlyph(
        Icons.error,
        size: 26,
        color: colors.bad,
      ),
      _ => Container(
        width: 26,
        height: 26,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: now ? tones.accent : null,
          border: now ? null : Border.all(color: tones.secondary, width: 1.4),
        ),
        child: MediaQuery.withNoTextScaling(
          child: text(
            '$number',
            14,
            weight: FontWeight.w600,
            color: now ? tones.canvas : tones.secondary,
            phone: PhoneText.second,
          ),
        ),
      ),
    };
    return Semantics(
      label: '$number. $name, $spoken',
      excludeSemantics: true,
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 8),
        child: Row(
          children: [
            SizedBox(width: 28, child: badge),
            const SizedBox(width: 12),
            Expanded(
              child: text(
                name,
                PhoneType.row,
                weight: now ? FontWeight.w600 : FontWeight.w400,
                color: waiting ? tones.secondary : tones.ink,
                tracking: -.12,
              ),
            ),
          ],
        ),
      ),
    );
  }
}
