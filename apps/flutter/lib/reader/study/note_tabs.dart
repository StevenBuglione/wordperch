import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/study_entry.dart';
import '../../domain/study_shortcuts.dart';
import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../../ui/reader_segments.dart';
import '../../ui/riding_title.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../notes/strip.dart';
import '../phone_chrome.dart';
import '../settings/heading.dart';
import 'layout.dart';
import 'surface.dart';

class NoteTabs extends StatefulWidget {
  const NoteTabs(
    this.session,
    this.item,
    this.child, {
    this.inset,
    this.heading,
    this.leaving,
    this.reading = false,
    super.key,
  });
  final LibrarySession session;
  final Json item;
  final Widget child;
  final double? inset;
  final Widget? heading, leaving;
  final bool reading;
  @override
  State<NoteTabs> createState() => _NoteTabsState();
}

enum _NoteTab { note, explain, practice }

class _NoteTabsState extends State<NoteTabs> {
  _NoteTab tab = _NoteTab.note;
  final _pages = GlobalKey();

  void _headingFollows() {
    final pages = _pages.currentContext;
    if (!mounted || pages == null) return;
    ScrollPosition? shown;
    void look(Element part) {
      if (shown != null) return;
      if (part.widget case Offstage(offstage: true)) return;
      if (part case StatefulElement(state: final ScrollableState scroll)
          when axisDirectionToAxis(scroll.axisDirection) == Axis.vertical &&
              scroll.position.hasContentDimensions) {
        shown = scroll.position;
        return;
      }
      part.visitChildElements(look);
    }

    pages.visitChildElements(look);
    ScrollMetricsNotification(
      metrics:
          shown?.copyWith() ??
          FixedScrollMetrics(
            minScrollExtent: 0,
            maxScrollExtent: 0,
            pixels: 0,
            viewportDimension: 0,
            axisDirection: AxisDirection.down,
            devicePixelRatio: MediaQuery.devicePixelRatioOf(pages),
          ),
      context: pages,
    ).dispatch(pages);
  }

  @override
  Widget build(BuildContext context) {
    final n = widget.item;
    final book = n['bookId'] as String?;
    final allowed =
        widget.session.reader.canAsk &&
        !widget.session.offline &&
        book != null &&
        placedPassage(n) &&
        !anchoredElsewhere(n);
    final active = !allowed && tab == _NoteTab.explain ? _NoteTab.note : tab;
    void choose(_NoteTab name) {
      FocusManager.instance.primaryFocus?.unfocus();
      setState(() => tab = name);
      WidgetsBinding.instance.addPostFrameCallback((_) => _headingFollows());
    }

    final w = context.words;
    final labels = {
      _NoteTab.note: w.notesTabNote,
      if (allowed) _NoteTab.explain: w.notesTabExplain,
      _NoteTab.practice: w.notesTabPractice,
    };
    final segments = widget.reading;
    final strip = Padding(
      padding: EdgeInsets.fromLTRB(
        widget.inset ?? 16,
        8,
        widget.inset ?? 16,
        6,
      ),
      child: segments
          ? Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 440),
                child: GlassSurface(
                  child: ReaderSegments<_NoteTab>(
                    tabs: true,
                    values: labels,
                    selected: active,
                    choose: choose,
                  ),
                ),
              ),
            )
          : NoteStrip(
              labels.values.toList(),
              labels.keys.toList().indexOf(active),
              (i) => choose(labels.keys.elementAt(i)),
            ),
    );
    final pages = Stack(
      key: _pages,
      fit: StackFit.expand,
      children: [
        Offstage(
          offstage: active != _NoteTab.note,
          child: ExcludeFocus(
            excluding: active != _NoteTab.note,
            child: widget.child,
          ),
        ),
        if (active == _NoteTab.practice) _Practice(n),
        if (active == _NoteTab.explain)
          StudySurface(
            widget.session,
            book!,
            n['bookTitle'] as String,
            {'mode': 'explain', 'noteId': n['id']},
            note: n,
            key: ValueKey((n['id'], n['revision'])),
            onClose: () => choose(_NoteTab.note),
          ),
      ],
    );
    return UnderFloating(
      Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          ?widget.heading,
          if (widget.leaving case final leaving?)
            RidingBar(leaving: BesideGlass(leaving), held: strip)
          else
            strip,
        ],
      ),
      pages,
      floats: widget.heading != null,
    );
  }
}

(String, String) recallPrompt(ReaderStrings w, Json item) {
  final entry = StudyEntry.parse(item['body'] as String? ?? '');
  if (entry.format != EntryFormat.note) {
    return (entry.front.trim(), entry.back.trim());
  }
  final quote = (item['quote'] as String? ?? '').trim();
  final line = entry.front.trim().split('\n').first.trim();
  final headline = line.isNotEmpty
      ? line
      : quote.isNotEmpty
      ? quote
      : item['title'] as String? ?? '';
  if (quote.isNotEmpty && quote != headline) return (headline, quote);
  Match? best;
  for (final m in RegExp(
    r'[\p{L}\p{N}]{3,}',
    unicode: true,
  ).allMatches(headline)) {
    if (best == null || m.end - m.start > best.end - best.start) best = m;
  }
  return (
    best == null
        ? w.notesRecallFallback
        : headline.replaceRange(best.start, best.end, '_____'),
    headline,
  );
}

class _Practice extends StatefulWidget {
  const _Practice(this.item);
  final Json item;
  @override
  State<_Practice> createState() => _PracticeState();
}

class _PracticeState extends State<_Practice> {
  bool reveal = false;
  @override
  Widget build(BuildContext context) {
    final (prompt, answer) = recallPrompt(context.words, widget.item);

    final recall =
        (StudyEntry.parse(widget.item['body'] as String? ?? '').format ==
            EntryFormat.note) &&
        answer == (widget.item['quote'] as String? ?? '').trim() &&
        prompt != answer;
    final response = Padding(
      padding: const EdgeInsets.only(top: 20),
      child: Semantics(
        liveRegion: true,
        child: text(answer, 21, height: 1.42, phone: PhoneText.lead),
      ),
    );
    return Align(
      alignment: AlignmentDirectional.topStart,
      child: SingleChildScrollView(
        padding:
            EdgeInsets.fromLTRB(
              20,
              displayOf(context).short ? 12 : 48,
              20,
              32 + PhoneChrome.clearanceOf(context),
            ) +
            HeadingRoom.inset(context),
        child: StudyMotion(
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(
                prompt.contains('_____')
                    ? context.words.studyFillMissingWord
                    : recall
                    ? context.words.notesRecallPassage
                    : context.words.notesFromMemory,
                16,
                color: muted,
                phone: PhoneText.second,
              ),
              gap(14),
              Semantics(
                header: true,
                child: text(
                  prompt,
                  25,
                  label: true,
                  height: 1.32,
                  phone: PhoneText.heading,
                ),
              ),
              AnimatedSize(
                duration: motion(context, 280),
                curve: curve,
                alignment: AlignmentDirectional.topStart,
                child: reveal ? StudyMotion(response) : const SizedBox.shrink(),
              ),
              gap(22),
              action(
                reveal
                    ? context.words.commonTryAgain
                    : context.words.studyRevealAnswer,
                reveal ? Icons.refresh : Icons.visibility_outlined,
                () => setState(() => reveal = !reveal),
                primary: true,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
