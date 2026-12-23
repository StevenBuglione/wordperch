import 'package:material_ui/material_ui.dart';

import '../../../domain/stage_event.dart';
import '../../../kit.dart';
import '../../../ui/haptics.dart';
import '../../../ui/stage/look.dart';
import '../../../ui/wp_glyph.dart';
import '../session.dart';
import 'copy.dart';
import 'run.dart';

class StageFootnote extends StatelessWidget {
  const StageFootnote(this.run, this.look, this.open, {super.key});
  final StageRun run;
  final StageLook look;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final show = run.show;
    final event = show.shown?.event;
    final blue = GlassSurface.selection(context);
    final (String words, Color color, VoidCallback? tap) = switch (event) {
      _ when show.looking != null => (
        LiveCopy.backToNow,
        blue,
        () => run.look(null),
      ),
      _ when run.next != null => (
        LiveCopy.next(run.next!.words),
        look.ink,
        null,
      ),
      _ when run.reading != null && run.live.phase != LivePhase.interrupted => (
        LiveCopy.reading(run.reading!),
        look.quiet,
        null,
      ),
      StageEvent(source: StageSource.quoted, chapter: final int chapter) => (
        LiveCopy.chapter(chapter),
        blue,
        open,
      ),
      StageEvent(source: StageSource.whatIf) => (
        LiveCopy.whatIf,
        look.quiet,
        null,
      ),
      StageEvent(source: StageSource.reading) => (
        LiveCopy.readingOf(run.live.agent),
        look.quiet,
        null,
      ),
      _ => ('', look.quiet, null),
    };
    final line = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (tap == open) ...[
          WpGlyph(Icons.menu_book_outlined, size: 17, color: color),
          gap(7),
        ],
        Flexible(child: Text(words, maxLines: 1, style: look.small(color))),
        if (tap != null) ...[
          gap(2),
          WpGlyph(Icons.chevron_right, size: 15, color: color),
        ],
      ],
    );
    return MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.4,
      child: SizedBox(
        height: 44,
        child: AnimatedSwitcher(
          duration: motion(context, 320),
          layoutBuilder: (now, before) => Stack(
            alignment: Alignment.centerLeft,
            children: [...before, ?now],
          ),
          child: Padding(
            key: ValueKey(words),
            padding: const EdgeInsets.symmetric(horizontal: StageLook.margin),
            child: tap == null
                ? line
                : Press(
                    words,
                    () {
                      Haptics.press();
                      tap();
                    },
                    ConstrainedBox(
                      constraints: const BoxConstraints(minHeight: 44),
                      child: line,
                    ),
                    grow: false,
                  ),
          ),
        ),
      ),
    );
  }
}

class StageChoices extends StatelessWidget {
  const StageChoices(this.run, this.look, {super.key});
  final StageRun run;
  final StageLook look;

  @override
  Widget build(BuildContext context) {
    final ask = run.show.ask;
    if (ask == null) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: StageLook.margin),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(ask.text, style: look.spoken(26)),
          gap(14),
          Wrap(
            spacing: 10,
            runSpacing: 10,
            children: [
              for (final choice in ask.choices)
                GlassSurface(
                  radius: 23,
                  child: Press(
                    choice.text,
                    () {
                      Haptics.select();
                      run.touch('answer', choice.id, choice.text);
                    },
                    Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 18,
                        vertical: 12,
                      ),
                      child: Text(choice.text, style: look.detail(look.ink)),
                    ),
                    grow: false,
                    radius: 23,
                  ),
                ),
            ],
          ),
          gap(6),
        ],
      ),
    );
  }
}
