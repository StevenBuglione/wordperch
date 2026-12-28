import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../data/api.dart';
import '../data/discovery.dart';
import '../data/notes.dart';
import '../data/reader_lookup.dart';
import '../domain/reader_citation.dart';
import '../domain/text_anchor.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'chapter_name.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'phone_xray_context.dart';
import 'reading_session.dart';

sealed class XrayTarget {}

class Moment extends XrayTarget {
  Moment(this.href, this.start, {this.citation});
  final ReaderCitation? citation;
  final String href;
  final int start;
}

class Question extends XrayTarget {
  Question(this.prompt);
  final String prompt;
}

class Mentions extends XrayTarget {
  Mentions(this.name);
  final String name;
}

class XrayPerson extends StatefulWidget {
  const XrayPerson(
    this.lookup,
    this.notes,
    this.name,
    this.select, {
    required this.reader,
    this.panel = false,
    super.key,
  });
  final bool panel;
  final ReadingSession reader;
  final ReaderLookup lookup;
  final Annotations notes;
  final String name;
  final ValueChanged<String> select;
  @override
  State<XrayPerson> createState() => _XrayPerson();
}

class _XrayPerson extends State<XrayPerson> {
  late Future<Json> data = widget.lookup.person(widget.name);
  Completer<void>? request;
  Retold? noticeSaid;
  String? get notice => noticeSaid?.call(shownWords);
  Json? about;
  bool saving = false, saved = false;
  Retold? confirmationSaid;
  String? get confirmation => confirmationSaid?.call(shownWords);
  void cancel() {
    final active = request;
    request = null;
    if (active != null && !active.isCompleted) active.complete();
  }

  @override
  void dispose() {
    cancel();
    super.dispose();
  }

  Future<void> describe(Json offer) async {
    if (request != null) return;
    final pending = Completer<void>();
    setState(() => request = pending);
    try {
      final answer = await widget.lookup.describe(widget.name, offer, pending);
      if (!mounted || request != pending) return;
      final body = answer['about'] as Json?;
      if (answer['name'] == widget.name && body?['written'] == true) {
        about = body;
      } else {
        noticeSaid = (w) => w.readerXrayNoPassage;
      }
    } on Object catch (e) {
      if (mounted && request == pending) {
        final unbacked = e is ApiFailure && e.code == 'ai_answer_empty';
        noticeSaid = (w) => unbacked ? w.readerXrayNoPassage : humanError(e);
      }
    } finally {
      if (mounted && request == pending) setState(() => request = null);
    }
  }

  void open(Json passage) {
    final href = passage['href'] as String;
    final start = passage['start'] as int;
    Navigator.pop(
      context,
      Moment(
        href,
        start,
        citation: ReaderCitation(
          widget.lookup.book,
          '$href#$start',
          passage['quote'] as String,
          end: passage['end'] as int?,
        ),
      ),
    );
  }

  Future<void> save(Json moment) async {
    if (saving || saved) return;
    setState(() => saving = true);
    try {
      final lookup = widget.lookup;
      final href = moment['href'] as String;
      final start = moment['start'] as int, end = moment['end'] as int;
      final source = await lookup.editions.chapter(lookup.edition, href);
      if (!mounted) return;
      final excerpt = moment['quote'] as String;
      final quote = anchorQuote(source, start, end);
      if (quote == null ||
          quote.isEmpty ||
          excerpt != quote && excerpt != '$quote…') {
        throw const ApiFailure(409, 'changed');
      }
      final description = about?['because'] ?? about?['subtitle'];
      await widget.notes.create(
        lookup.book,
        href: href,
        text: source,
        start: start,
        end: end,
        body:
            '${widget.name}${description == null ? '' : ': $description'} #xray',
        chapter: moment['chapter'] as int?,
        id: const Uuid().v4(),
      );
      saved = true;
      confirmationSaid = (w) => w.readerSavedToNotebook(widget.name);
    } on Object catch (e) {
      confirmationSaid = (_) => humanError(e);
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  @override
  Widget build(BuildContext context) => Pending(
    data,
    content,
    retry: () {
      setState(() {
        data = widget.lookup.person(widget.name);
      });
    },
  );
  Widget content(Json p) {
    final moments = items(p, 'moments'), links = items(p, 'connections');
    final offer = p['offer'] as Json?;
    final canDescribe = offer != null && about == null && notice == null;
    final counts = (p['chapters'] as List? ?? const <int>[]).cast<int>();
    final first = p['firstChapter'];
    final words = context.words;
    final tone = Tones.of(context);
    final total = p['total'] as int? ?? 0;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        text(
          first == null
              ? words.readerXrayMentions(total, total)
              : words.readerXrayMentionsFirst(total, total, first),
          16,
          color: tone.secondary,
          align: widget.panel ? TextAlign.center : TextAlign.start,
          phone: PhoneText.second,
        ),
        gap(12),
        if (confirmation != null)
          Padding(
            padding: const EdgeInsets.only(bottom: 8),
            child: Semantics(
              liveRegion: true,
              child: text(
                confirmation!,
                15,
                align: widget.panel ? TextAlign.center : TextAlign.start,
              ),
            ),
          ),
        Semantics(
          liveRegion: true,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (about case final Json info) ...[
                for (final line in [
                  info['subtitle'],
                  info['because'],
                  ...(info['facts'] as List? ?? const <String>[]),
                ].whereType<String>())
                  Padding(
                    padding: const EdgeInsets.only(bottom: 6),
                    child: text(
                      line,
                      18,
                      book: true,
                      height: 1.45,
                      phone: PhoneText.body,
                    ),
                  ),
                for (final passage in items(info, 'moments'))
                  ListTile(
                    contentPadding: EdgeInsets.zero,
                    title: text(
                      chapterOfPassage(context.words, widget.reader, passage),
                      14,
                      color: muted,
                      phone: PhoneText.second,
                    ),
                    subtitle: text(
                      passage['quote'] as String,
                      16,
                      book: true,
                      height: 1.42,
                    ),
                    onTap: () => open(passage),
                  ),
                text(
                  words.readerXrayFromReading(offer?['model']),
                  14,
                  color: muted,
                  phone: PhoneText.second,
                ),
              ] else if (notice != null)
                text(notice!, 15, color: muted)
              else if (request != null)
                text(context.words.readerXrayPreparing, 15, color: muted)
              else if (offer != null)
                text(words.readerXrayAnswers(offer['model']), 15, color: muted),
            ],
          ),
        ),
        if (!widget.panel ||
            canDescribe ||
            request != null ||
            about != null ||
            notice != null)
          gap(12),
        Wrap(
          alignment: widget.panel ? WrapAlignment.center : WrapAlignment.start,
          spacing: 8,
          runSpacing: 8,
          children: [
            if (request != null)
              action(context.words.settingsStop, Icons.stop, () {
                cancel();
                setState(() => noticeSaid = (w) => w.readerStopped);
              })
            else if (canDescribe)
              action(
                context.words.readerXrayDescribe,
                Icons.auto_awesome_outlined,
                () => describe(offer),
              )
            else
              action(
                context.words.appTabAsk,
                Icons.forum_outlined,
                () => Navigator.pop(
                  context,
                  Question(
                    p['kind'] == 'place'
                        ? context.words.tvReaderWhatIs(widget.name)
                        : context.words.addingFindAuthor(widget.name),
                  ),
                ),
              ),
            action(
              context.words.readerXrayMentionsShort,
              Icons.search,
              () => Navigator.pop(context, Mentions(widget.name)),
            ),
            if (widget.panel && saved)
              Semantics(
                label: words.studySaved,
                child: SizedBox.square(
                  dimension: UiSize.action,
                  child: Center(
                    child: WpGlyph(
                      Icons.bookmark,
                      size: 20,
                      color: tone.accent,
                    ),
                  ),
                ),
              ),
            if (moments.isNotEmpty && !saved)
              if (widget.panel)
                Tooltip(
                  message: saving ? words.commonSaving : words.commonSave,
                  excludeFromSemantics: true,
                  child: circle(
                    saving ? words.commonSaving : words.commonSave,
                    saving ? Icons.more_horiz : Icons.bookmark_outline,
                    () => save(moments.first),
                    size: UiSize.action,
                    inRow: true,
                  ),
                )
              else
                action(
                  saving ? words.commonSaving : words.commonSave,
                  Icons.bookmark_outline,
                  () => save(moments.first),
                ),
          ],
        ),
        if (widget.panel)
          PhoneXrayContext(
            chapter: (passage) =>
                chapterOfPassage(context.words, widget.reader, passage),
            moments: moments,
            links: links,
            select: widget.select,
            jump: open,
            chart: counts.length > 1 ? _Counts(counts, widget.reader) : null,
          )
        else ...[
          if (counts.isNotEmpty) ...[
            gap(22),
            text(
              context.words.notesOrderByChapter,
              15,
              bold: true,
              color: muted,
            ),
            gap(10),
            _Counts(counts, widget.reader),
          ],
          if (links.isNotEmpty) ...[
            gap(22),
            text(context.words.clientConnections, 15, bold: true, color: muted),
            gap(10),
            Wrap(
              spacing: 8,
              runSpacing: 8,
              children: [
                for (final link in links)
                  action(
                    link['name'] as String,
                    null,
                    () => widget.select(link['name'] as String),
                  ),
              ],
            ),
          ],
        ],
        if (!widget.panel && moments.isNotEmpty) ...[
          gap(22),
          text(context.words.readerXrayMoments, 15, bold: true, color: muted),
          for (final m in moments)
            ListTile(
              contentPadding: EdgeInsets.zero,
              title: text(
                chapterOfPassage(context.words, widget.reader, m),
                15,
                color: muted,
              ),
              subtitle: text(
                m['quote'] as String,
                17,
                book: true,
                lines: 3,
                height: 1.4,
              ),
              trailing: const WpGlyph(Icons.chevron_right),
              onTap: () => Navigator.pop(
                context,
                Moment(m['href'] as String, m['start'] as int),
              ),
            ),
        ],
      ],
    );
  }
}

class _Counts extends StatelessWidget {
  const _Counts(this.counts, this.reader);
  final List<int> counts;
  final ReadingSession reader;
  @override
  Widget build(BuildContext context) {
    final peak = counts.fold(1, (a, b) => a > b ? a : b);
    final tone = Tones.of(context), here = chapterCounted(reader);
    return SizedBox(
      height: 48,
      child: ListView.builder(
        itemCount: counts.length,
        scrollDirection: Axis.horizontal,
        itemBuilder: (c, i) {
          final (:number, :name) = chapterCalled(reader, i + 1);
          final said =
              name ??
              (number == null
                  ? c.words.studyPassage
                  : c.words.libraryChapter(number));
          return Semantics(
            label: '$said, ${c.words.readerXrayMentions(counts[i], counts[i])}',
            child: ExcludeSemantics(
              child: SizedBox(
                width: 30,
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.end,
                  children: [
                    Container(
                      height: 2 + 24 * counts[i] / peak,
                      width: 20,
                      decoration: BoxDecoration(
                        color: i + 1 == here
                            ? gold
                            : tone.ink.withValues(
                                alpha: counts[i] > 0 ? .5 : .14,
                              ),
                        borderRadius: BorderRadius.circular(3),
                      ),
                    ),
                    SizedBox(
                      height: 20,
                      child: FittedBox(
                        child: text(
                          number == null ? '' : '$number',
                          12,
                          color: muted,
                          phone: PhoneText.note,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          );
        },
      ),
    );
  }
}
