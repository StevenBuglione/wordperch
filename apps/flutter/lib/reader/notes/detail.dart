import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/note_facts.dart';
import '../../domain/note_markup.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../../ui/readable_text.dart';
import '../../ui/riding_title.dart';
import '../../ui/worded_end.dart';
import '../../ui/wp_glyph.dart';
import '../answers/prose.dart';
import '../chat/answer_text.dart';
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../note_list.dart';
import '../notebook_index.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../settings/heading.dart';
import '../study/entry_controls.dart';
import '../study/layout.dart';
import '../study/note_tabs.dart';
import 'hold.dart';
import 'placed.dart';
import 'writing.dart';

class NoteDetail extends StatelessWidget {
  const NoteDetail(
    this.session,
    this.index,
    this.note, {
    required this.back,
    required this.edit,
    required this.history,
    required this.read,
    required this.ask,
    required this.tag,
    required this.related,
    this.tabs,
    super.key,
  });
  final Key? tabs;
  final LibrarySession session;
  final NotebookIndex index;
  final NoteFacts note;
  final VoidCallback? back, edit, history, read;
  final ValueChanged<String?>? ask;
  final ValueChanged<String> tag;
  final ValueChanged<Json> related;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context),
        tv = d.couch,
        t = Tones.of(context),
        w = context.words;
    final queue = tv ? null : session.notes.queue;
    final pinned = index.pins.ids.contains(note.id);
    final split = back == null;
    final kind = note.entry.format != EntryFormat.note
        ? note.entry.format.title(w)
        : switch (note.category) {
            NoteCategory.highlight => w.notesKindHighlight,
            NoteCategory.note => w.notesKindNote,
            NoteCategory.question => w.notesKindQuestion,
            NoteCategory.quote => w.notesKindQuote,
          };
    final pad = tv
        ? 42.0
        : split
        ? 30.0
        : d.short
        ? 14.0
        : onPhone(context, UiEdge.page, 18.0);
    final size = tv ? 64.0 : 44.0;
    final tools = [
      circle(
        pinned ? w.notesUnpin : w.notesPin,
        pinned ? Icons.bookmark : Icons.bookmark_add_outlined,
        () => unawaited(pinNote(context, index, note.id)),
        primary: pinned && !d.mobile,
        tint: pinned && d.mobile ? GlassSurface.selection(context) : null,
        flat: d.mobile,
        size: size,
      ),
      if (history != null)
        circle(
          w.notesHistory,
          Icons.history,
          history!,
          size: size,
          flat: d.mobile,
        ),
      if (edit != null)
        circle(
          w.notesEditNote,
          Icons.edit_outlined,
          edit!,
          size: size,
          flat: d.mobile,
        ),
    ];
    final preview = NoteContent(
      note,
      index.catalog,
      read: read,
      ask: ask,
      tag: tag,
      related: related,
      split: split,
    );
    final page = ReachTop(
      fades: !d.mobile,
      (context, status) => ColoredBox(
        color: split || d.abreast
            ? Colors.transparent
            : d.mobile
            ? t.navigationCanvas
            : t.canvas,
        child: LayoutBuilder(
          builder: (context, box) {
            final tiny = box.maxHeight < 120;
            final named = Semantics(
              container: true,
              header: true,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                spacing: 4,
                children: [
                  text(
                    note.book,
                    tv ? 25 : 17,
                    bold: true,
                    lines: d.short ? 1 : 2,
                  ),
                  text(
                    [
                      if (note.location.isNotEmpty) note.placeIn(context.words),
                      kind,
                    ].join(d.mobile ? ' · ' : '  ·  '),
                    tv
                        ? 21
                        : d.mobile && d.w < 390
                        ? 13
                        : onPhone(context, 13, 14),
                    color: muted,
                    lines: stacksRows(context) ? 2 : 1,
                  ),
                  if (note.author.isNotEmpty)
                    text(
                      w.notesAddedBy(note.author),
                      tv ? 21 : 14,
                      color: muted,
                      lines: 2,
                      phone: PhoneText.second,
                    ),
                  if (queue != null && queue.contains(note.id))
                    Semantics(
                      container: true,
                      liveRegion: true,
                      child: text(
                        queue.conflict(note.id) == null
                            ? w.notesWaitingToSync
                            : w.notesChangedElsewhere,
                        14,
                        color: muted,
                        lines: d.short ? 1 : 2,
                        phone: PhoneText.second,
                      ),
                    ),
                ],
              ),
            );
            final heading = tiny
                ? const SizedBox.shrink()
                : Padding(
                    padding: EdgeInsets.fromLTRB(
                      pad,
                      d.short
                          ? 4
                          : split
                          ? 30
                          : status + 10,
                      pad,
                      d.short ? 2 : 10,
                    ),
                    child: Row(
                      spacing: tv
                          ? 18
                          : box.maxWidth < 390
                          ? 4
                          : 10,
                      children: [
                        if (back != null)
                          if (d.mobile)
                            GlassSurface(
                              child: circle(
                                w.notesBackToList,
                                Icons.chevron_left,
                                back!,
                                flat: true,
                              ),
                            )
                          else
                            circle(
                              w.notesBackToList,
                              Icons.chevron_left,
                              back!,
                            ),
                        if (split && note.note['bookId'] != null)
                          NoteCover(session, note, tv ? 48 : 42),
                        if (d.roomy)
                          const Spacer()
                        else
                          Expanded(
                            child: MediaQuery.withClampedTextScaling(
                              maxScaleFactor: 1.4,
                              child: RidingTitle(named),
                            ),
                          ),
                        if (d.mobile)
                          GlassSurface(
                            child: Row(
                              mainAxisSize: MainAxisSize.min,
                              children: tools,
                            ),
                          )
                        else
                          ...tools,
                      ],
                    ),
                  );
            return NoteTabs(
              session,
              note.note,
              d.abreast ? StudyMotion(preview) : preview,
              heading: d.roomy && !tiny
                  ? Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        heading,
                        Padding(
                          padding: EdgeInsets.fromLTRB(pad, 12, pad, 14),
                          child: Row(
                            spacing: 14,
                            children: [
                              if (note.note['bookId'] != null)
                                NoteCover(session, note, 42),
                              Expanded(child: named),
                            ],
                          ),
                        ),
                      ],
                    )
                  : heading,
              inset: pad,
              reading: true,
              key: tabs,
            );
          },
        ),
      ),
    );
    return d.mobile && !d.abreast ? StudyMotion(page) : page;
  }
}

class NoteContent extends StatelessWidget {
  const NoteContent(
    this.n,
    this.catalog, {
    required this.read,
    required this.ask,
    required this.tag,
    required this.related,
    required this.split,
    super.key,
  });
  final NoteFacts n;
  final NoteCatalog catalog;

  final VoidCallback? read;
  final ValueChanged<String?>? ask;
  final ValueChanged<String> tag;
  final ValueChanged<Json> related;
  final bool split;

  Widget _selectable(
    String value, {
    required TextStyle style,
    bool heading = false,
  }) {
    return ReadableText(value, style: style, heading: heading);
  }

  Widget _formatted(String words, bool phone, double size) => SelectionArea(
    child: phone ? AnswerProse(words) : AnswerText(words, size),
  );

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context),
        tv = d.couch,
        t = Tones.of(context),
        w = context.words;
    final k = tv ? 1.48 : 1.0;
    final headline = n.headline.trim();
    final emphasis =
        n.category == NoteCategory.quote ||
        n.category == NoteCategory.highlight;
    final formatted =
        n.entry.format == EntryFormat.note &&
        headline == n.prose.trim() &&
        carriesMarkup(headline);
    final paragraph =
        d.mobile &&
            !formatted &&
            !emphasis &&
            n.entry.format == EntryFormat.note &&
            headline == n.prose
        ? RegExp(r'^[^\r\n]{1,120}\r?\n[ \t]*\r?\n').firstMatch(headline)
        : null;
    final title = paragraph == null ? headline : paragraph[0]!.trimRight();
    final body = paragraph != null
        ? headline.substring(paragraph.end).trimLeft()
        : n.entry.format != EntryFormat.note
        ? readingCopy(n.entry.back)
        : n.prose;
    final quote = n.quote.trim();
    final excerpt = quote.replaceAll(RegExp(r'^“|”$'), '');
    final marker = n.entry.format == EntryFormat.note
        ? null
        : n.entry.format.name;
    final labels = n.tags.where((v) => v != marker);
    final question =
        headline.endsWith('?') &&
            headline.length >= 2 &&
            headline.length <= 300 &&
            n.entry.format != EntryFormat.flashcard
        ? headline
        : null;
    final narrow = d.mobile && d.w < 390;
    final inlineTags = d.mobile && d.short;
    final tags = [
      for (final label in labels)
        action(
          '#$label',
          null,
          () => tag(label),
          tv: tv,
          flat: d.mobile,
          size: d.mobile ? 44 : null,
          tint: d.mobile ? GlassSurface.selection(context) : null,
        ),
    ];
    final connections =
        StyleScope.of(context)?.settings.chrome.enabled('connections') ?? true;
    final exact = connections ? catalog.onPassage(n) : const <NoteFacts>[];
    final links = connections ? catalog.related(n) : const <Connection>[];
    Widget link(NoteFacts other, [String? reason]) => Press(
      other.brief,
      () => related(other.note),
      Padding(
        padding: const EdgeInsets.symmetric(vertical: 9, horizontal: 6),
        child: Row(
          children: [
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 4,
                children: [
                  text(
                    [
                      other.location.isEmpty
                          ? other.book
                          : other.placeIn(context.words),
                      ?reason,
                    ].join('  ·  '),
                    14 * k,
                    lines: stacksRows(context) ? 3 : 1,
                    color: muted,
                    phone: PhoneText.note,
                  ),
                  text(
                    d.mobile ? other.brief.split('\n').first : other.brief,
                    18 * k,
                    label: true,
                    lines: 2,
                    phone: PhoneText.body,
                  ),
                  if (d.mobile && other.brief.contains('\n'))
                    text(
                      other.brief
                          .substring(other.brief.indexOf('\n'))
                          .trim()
                          .replaceAll(RegExp(r'\s+'), ' '),
                      15,
                      color: muted,
                      lines: 1,
                    ),
                ],
              ),
            ),
            WpGlyph(Icons.chevron_right, size: 18 * k),
          ],
        ),
      ),
      radius: onPhone(context, UiCorner.cell, 14),
    );
    return SingleChildScrollView(
      padding:
          EdgeInsets.fromLTRB(
            tv
                ? 42
                : split
                ? 30
                : onPhone(context, UiEdge.page, 18),
            d.short ? 10 : 18,
            tv
                ? 42
                : split
                ? 30
                : onPhone(context, UiEdge.page, 18),
            (split ? 32 : 60) + PhoneChrome.clearanceOf(context),
          ) +
          HeadingRoom.inset(context),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: tv ? 26 : 18,
        children: [
          if (formatted)
            _formatted(headline, d.mobile, 18 * k)
          else
            _selectable(
              title,
              heading: true,
              style: type(
                (title.length > 180
                        ? onPhone(context, 20, 21)
                        : split
                        ? 30
                        : onPhone(context, 28, 27)) *
                    k,
                book: emphasis || !d.mobile,
                weight: emphasis || !d.mobile ? null : FontWeight.w700,
                height: 1.28,
                color: t.ink,
              ).copyWith(fontStyle: emphasis ? FontStyle.italic : null),
            ),
          if (body.isNotEmpty && body != title && !formatted)
            if (carriesMarkup(body))
              _formatted(body, d.mobile, 18 * k)
            else
              _selectable(
                body,
                style: type(
                  onPhone(context, 17, 18 * k),
                  height: 1.48,
                  color: d.mobile ? t.ink : t.secondary,
                ),
              ),
          if (quote.isNotEmpty &&
              quote != title &&
              quote != body &&
              !headline.contains(excerpt.characters.take(60).toString()))
            if (phoneWriting(context))
              WritingQuote(quote)
            else
              Container(
                padding: const EdgeInsetsDirectional.only(start: 16),
                decoration: BoxDecoration(
                  border: BorderDirectional(
                    start: BorderSide(color: t.secondary, width: 3),
                  ),
                ),
                child: _selectable(
                  quote,
                  style: type(
                    onPhone(context, 17, 19 * k),
                    book: true,
                    height: 1.45,
                    color: t.secondary,
                  ).copyWith(fontStyle: FontStyle.italic),
                ),
              ),
          if (n.elsewhere)
            text(
              w.notesAnchoredElsewhere,
              14 * k,
              color: muted,
              phone: PhoneText.second,
            ),
          if (tags.isNotEmpty && !inlineTags)
            Wrap(spacing: 6, runSpacing: 6, children: tags),
          if (read != null || ask != null || (inlineTags && tags.isNotEmpty))
            Wrap(
              spacing: narrow ? 4 : 9,
              runSpacing: 10,
              children: [
                if (read != null)
                  action(
                    readNoteLabel(w, n),
                    Icons.menu_book_outlined,
                    read!,
                    primary: true,
                    size: d.mobile ? 44 : null,
                    tv: tv,
                  ),
                if (ask != null)
                  action(
                    question == null ? w.notesAsk : w.notesAskQuestion,
                    narrow ? null : Icons.auto_awesome_outlined,
                    () => ask!(question),
                    flat: d.mobile,
                    size: d.mobile ? 44 : null,
                    tv: tv,
                  ),
                if (inlineTags) ...tags,
              ],
            ),
          if (exact.isNotEmpty) ...[
            Semantics(
              header: true,
              child: text(
                w.notesOnPassage,
                16 * k,
                bold: true,
                phone: PhoneText.body,
              ),
            ),
            for (final other in exact) link(other),
          ],
          if (links.isNotEmpty) ...[
            Semantics(
              header: true,
              child: text(
                w.notesRelated,
                16 * k,
                bold: true,
                phone: PhoneText.body,
              ),
            ),
            for (final other in links)
              link(catalog.byId[other.note['id']]!, other.reason),
          ],
        ],
      ),
    );
  }
}
