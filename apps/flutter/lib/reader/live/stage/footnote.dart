import 'package:material_ui/material_ui.dart';

import '../../../domain/stage_event.dart';
import '../../../kit.dart';
import '../../../ui/faded_glass.dart';
import '../../../ui/haptics.dart';
import '../../../ui/stage/look.dart';
import '../../../ui/wp_glyph.dart';
import '../../i18n/language.dart';
import '../../notes/writing.dart';
import '../../voice/status.dart';
import 'run.dart';

StageEvent? _cited(StageRun run) => switch (run.talk.state?.cited) {
  final cited? => StageEvent(
    answer: 0,
    at: 0,
    surface: '',
    plain: '',
    source: StageSource.quoted,
    chapter: cited.chapter,
    quote: cited.quote,
    place: cited.place,
  ),
  _ => null,
};

class StageFootnote extends StatelessWidget {
  const StageFootnote(this.run, this.look, this.open, {super.key});
  static const height = 64.0;
  final StageRun run;
  final StageLook look;
  final ValueChanged<StageEvent> open;

  @override
  Widget build(BuildContext context) {
    final show = run.show;
    final event = show.shown?.event ?? _cited(run);
    final blue = GlassSurface.selection(context);
    final words = context.words;
    final deed = run.deed;
    final told = deed == null || deed.asks ? '' : deed.said(words);
    final deeds = run.talk.deeds;
    final wayBack = deeds?.wayBack == null ? null : deeds!.goBack;
    final (String label, VoidCallback? mend) = switch (deed) {
      final deed? when deed.undoable => (words.voiceUndo, deeds?.undo),
      final deed? when deed.moved => (words.liveGoBack, wayBack),
      _? when deeds?.chapterList != null => (
        words.readerContents,
        run.talk.readContents,
      ),
      _ => ('', null),
    };
    final VoidCallback? source = event?.place == null
        ? null
        : () => open(event!);
    final link = source == null ? look.quiet : blue;
    final (String note, Color color, VoidCallback? tap) = switch (event) {
      _ when show.looking != null => (
        words.liveBackToNow,
        blue,
        () => run.look(null),
      ),
      _ when run.next != null => (
        words.liveNext(run.next!.words),
        look.ink,
        null,
      ),
      _ when told.isNotEmpty => (told, look.ink, mend),
      _ when wayBack != null && source == null => (
        words.voiceBackHere,
        blue,
        wayBack,
      ),
      _ when run.reading != null => (
        words.liveReading('${run.reading}'),
        look.quiet,
        null,
      ),
      StageEvent(source: StageSource.quoted, chapter: final int chapter) => (
        words.liveChapter(chapter),
        link,
        source,
      ),
      StageEvent(source: StageSource.reading, chapter: final int chapter) => (
        words.liveBasedOn(chapter),
        link,
        source,
      ),
      StageEvent(source: StageSource.known, chapter: final int chapter)
          when source != null =>
        (words.liveChapter(chapter), blue, source),
      StageEvent(source: StageSource.whatIf) => (
        words.liveWhatIf,
        look.quiet,
        null,
      ),
      StageEvent(source: StageSource.reading) => (
        words.liveFrom(run.talk.agent?.name_ ?? ''),
        look.quiet,
        null,
      ),
      _ => ('', look.quiet, null),
    };
    final line = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (tap != null && tap == source) ...[
          WpGlyph(Icons.menu_book_outlined, size: 17, color: color),
          gap(7),
        ],
        Flexible(
          child: Text(
            note,
            maxLines: note == told ? null : 1,
            style: look.small(color),
          ),
        ),
        if (tap != null && tap == mend) ...[
          gap(10),
          Text(label, maxLines: 1, style: look.small(blue)),
        ] else if (tap != null) ...[
          gap(2),
          WpGlyph(Icons.chevron_right, size: 15, color: color),
        ],
      ],
    );
    return MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.4,
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: height),
        child: AnimatedSwitcher(
          duration: motion(context, 320),
          transitionBuilder: FadedGlass.between,
          layoutBuilder: (now, before) => Stack(
            alignment: Alignment.centerLeft,
            children: [...before, ?now],
          ),
          child: Padding(
            key: ValueKey(note),
            padding: EdgeInsets.fromLTRB(
              tap == null ? StageLook.margin : 16,
              0,
              92,
              0,
            ),
            child: tap == null
                ? BesideGlass(line)
                : GlassSurface(
                    radius: UiCorner.group,
                    overArtwork: true,
                    child: Press(
                      tap == mend ? '$note $label' : note,
                      () {
                        Haptics.press();
                        tap();
                      },
                      ConstrainedBox(
                        constraints: const BoxConstraints(minHeight: 44),
                        child: Padding(
                          padding: const EdgeInsets.fromLTRB(14, 8, 11, 8),
                          child: line,
                        ),
                      ),
                      grow: false,
                      radius: UiCorner.group,
                    ),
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
          gap(20),
          BesideGlass(Text(ask.text, style: look.said(24))),
          gap(14),
          Wrap(
            spacing: run.asks ? 10 : 28,
            runSpacing: 10,
            children: [
              for (final choice in ask.choices)
                if (!run.asks)
                  Semantics(
                    container: true,
                    child: BesideGlass(
                      Text(choice.text, style: look.detail(look.ink)),
                    ),
                  )
                else
                  GlassSurface(
                    radius: UiCorner.group,
                    child: Press(
                      choice.text,
                      () {
                        Haptics.set();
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
                      radius: UiCorner.group,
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

class DeedChoices extends StatelessWidget {
  const DeedChoices(this.run, this.look, {super.key});
  final StageRun run;
  final StageLook look;

  @override
  Widget build(BuildContext context) {
    final deed = run.deed;
    if (deed == null) return const SizedBox.shrink();
    final words = context.words;
    Widget choice(String label, {required bool yes}) => GlassSurface(
      radius: UiCorner.group,
      child: Press(
        label,
        () {
          Haptics.set();
          run.talk.deeds?.answer(yes: yes);
        },
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 12),
          child: Text(
            label,
            style: look.detail(
              yes ? GlassSurface.selection(context) : look.ink,
            ),
          ),
        ),
        grow: false,
        radius: UiCorner.group,
      ),
    );
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: StageLook.margin),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          gap(20),
          Semantics(
            liveRegion: true,
            child: BesideGlass(
              Text(deed.said(words), style: look.detail(look.ink)),
            ),
          ),
          if (deed.words case final said?) ...[
            gap(8),
            BesideGlass(
              Text(
                said,
                maxLines: 4,
                overflow: TextOverflow.ellipsis,
                style: look.spoken(26),
              ),
            ),
          ],
          if (deed.quote case final quote?) ...[
            gap(14),
            BesideGlass(WritingQuote(context.words.quoted(quote), limit: 3)),
          ],
          gap(14),
          Wrap(
            spacing: 10,
            runSpacing: 10,
            children: [
              choice(deed.yes(words), yes: true),
              choice(deed.no(words), yes: false),
            ],
          ),
          gap(6),
        ],
      ),
    );
  }
}
