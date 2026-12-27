import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../data/word_lookup.dart';
import '../domain/text_anchor.dart';
import '../kit.dart';
import '../ui/whole_label.dart';
import '../ui/wp_glyph.dart';
import 'book_search.dart';
import 'chapter_name.dart';
import 'components.dart';
import 'composer/book_chat.dart';
import 'composer/open_book.dart';
import 'i18n/language.dart';
import 'intelligence/connect_here.dart';
import 'library_session.dart';
import 'reading_session.dart';
import 'word_help.dart';

typedef _Choice = ({String action, String? href, int? start});

Future<void> showWord(
  BuildContext context,
  ReadingSession r,
  LibrarySession session,
  CatalogBook book,
  PickedWord word,
  ValueChanged<ReadRange> annotate,
) async {
  if (session.api.isDisplay) return;
  r.pause();
  final lookup = WordLookup(
    session.api,
    session.reader.id,
    book.id,
    r.edition.id,
    r.href,
    word,
  );
  final result = await showPanel<_Choice>(context, _Word(lookup, session, r));
  if (!context.mounted || result == null) return;
  switch (result.action) {
    case 'note':
      annotate(word.range);
    case 'saved':
      toast(context, context.words.readerWordSaved(word.text));
    case 'ask':
      await askInBook(
        context,
        session,
        book,
        question: context.words.readerAskWordHere(word.text),
        passage: _around(r, word),
      );
    case 'jump':
      await jumpTo(
        context,
        r,
        r.edition.chapters.indexOf(result.href!),
        result.start!,
      );
  }
}

PagePassage? _around(ReadingSession r, PickedWord word) {
  final range = wordAt(r.text, word.range.start)?.sentence;
  final quote = range == null
      ? null
      : anchorQuote(r.text, range.start, range.end);
  return range == null || quote == null
      ? null
      : (href: r.href, range: range, quote: quote);
}

class _Word extends StatefulWidget {
  const _Word(this.lookup, this.session, this.reader);
  final WordLookup lookup;
  final LibrarySession session;
  final ReadingSession reader;
  @override
  State<_Word> createState() => _WordState();
}

class _WordState extends State<_Word> {
  late final help = WordHelp(widget.lookup);
  final languageSearch = TextEditingController();
  late String? language = wordLanguages.contains(widget.reader.look.translateTo)
      ? widget.reader.look.translateTo
      : null;
  Future<Json>? translation;
  int tab = 0;
  bool busy = false;
  Retold? errorSaid;
  String? get error => errorSaid?.call(shownWords);
  @override
  void dispose() {
    help.dispose();
    languageSearch.dispose();
    super.dispose();
  }

  void done(String action, {String? href, int? start}) =>
      Navigator.pop(context, (action: action, href: href, start: start));
  Future<void> save() async {
    if (busy) return;
    final lookup = widget.lookup, w = lookup.word;
    setState(() => busy = true);
    try {
      await widget.session.notes.create(
        lookup.book,
        href: lookup.href,
        text: widget.reader.text,
        start: w.range.start,
        end: w.range.end,
        body: w.savedBody(help.found),
        chapter: widget.reader.asked(),
        id: const Uuid().v4(),
      );
      if (mounted) done('saved');
    } on Object catch (e) {
      if (mounted) setState(() => errorSaid = (_) => humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  void _translateAgain() {
    help.again();
    setState(() => translation = help.translate(language!));
  }

  void choose(String code) {
    FocusScope.of(context).unfocus();
    languageSearch.clear();
    setState(() {
      if (language != code || translation == null) {
        translation = help.translate(code);
      }
      language = code;
      widget.reader.look.setTranslateTo(code);
    });
  }

  @override
  Widget build(BuildContext context) =>
      ListenableBuilder(listenable: help, builder: _sheet);

  Widget _sheet(BuildContext context, Widget? _) {
    final data = help.found;
    final failed =
        error ?? (help.failure == null ? null : humanError(help.failure!));
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Expanded(
              child: text(
                widget.lookup.word.text,
                24,
                bold: true,
                book: true,
                lines: 2,
                phone: PhoneText.heading,
              ),
            ),
            circle(
              context.words.clientCloseWord,
              Icons.close,
              () => Navigator.pop(context),
              flat: true,
            ),
          ],
        ),
        gap(10),
        SegmentedButton<int>(
          showSelectedIcon: false,
          segments: [
            ButtonSegment(
              value: 0,
              label: Text(context.words.readerWordTabDefine),
            ),
            ButtonSegment(
              value: 1,
              label: Text(context.words.readerWordTabTranslate),
            ),
            ButtonSegment(
              value: 2,
              label: Text(context.words.readerXrayMentionsShort),
            ),
          ],
          selected: {tab},
          onSelectionChanged: (v) {
            FocusScope.of(context).unfocus();
            setState(() {
              tab = v.single;
              if (tab == 1 && language != null) {
                translation ??= help.translate(language!);
              }
            });
          },
        ),
        gap(14),
        if (failed != null)
          Semantics(
            liveRegion: true,
            child: text(failed, 16, color: muted, phone: PhoneText.second),
          ),
        if (tab < 2) WordRecipient(tab == 1 ? help.translates : help.defines),
        if (tab == 1)
          _translation()
        else if (data == null && failed == null)
          const LinearProgressIndicator()
        else if (data != null)
          Semantics(
            liveRegion: true,
            child: tab == 0 ? _definition(data) : _mentions(data),
          ),
        gap(20),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          alignment: WrapAlignment.center,
          children: [
            if (widget.session.reader.canAsk)
              action(context.words.appTabAsk, null, () => done('ask')),
            action(
              busy ? context.words.commonSaving : context.words.readerWordSave,
              null,
              save,
            ),
            action(
              context.words.readerOriginalHighlight,
              null,
              () => done('note'),
              primary: true,
            ),
          ],
        ),
      ],
    );
  }

  Widget _definition(Json data) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      if (data['partOfSpeech'] case final String part)
        text(part, 14, color: muted, phone: PhoneText.second),
      if (data['definition'] case final String meaning) ...[
        text(meaning, 19, book: true, height: 1.45, phone: PhoneText.body),
        gap(8),
        text(
          data['definedBy'] == 'dictionary'
              ? context.words.readerWordServerDictionary
              : context.words.readerWordDefinedByAi,
          13,
          color: muted,
        ),
      ] else if (help.waiting)
        const LinearProgressIndicator()
      else if (help.failure == null && help.needsAccount)
        NeedsAccount(
          widget.session,
          help.undefined(context.words),
          connected: help.again,
          task: 'word',
        )
      else if (help.failure == null)
        text(
          help.undefined(context.words),
          16,
          color: muted,
          phone: PhoneText.second,
        ),
    ],
  );

  String _comesUp(Json data) {
    final words = context.words, count = data['count'] as int;
    if (count == 0) {
      return data['upTo'] == null
          ? words.clientStartReadingToSeeMentions
          : words.clientNoMentionsYet;
    }
    return switch (data['firstChapter']) {
      final int first => words.readerXrayMentionsFirst(count, count, first),
      _ => words.readerXrayMentions(count, count),
    };
  }

  Widget _mentions(Json data) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      text(_comesUp(data), 16, color: muted, phone: PhoneText.second),
      for (final m in items(data, 'moments'))
        ListTile(
          title: text(
            chapterOfPassage(context.words, widget.reader, m),
            14,
            color: muted,
            phone: PhoneText.second,
          ),
          subtitle: text(m['quote'] as String, 17, book: true, height: 1.42),
          onTap: () =>
              done('jump', href: m['href'] as String, start: m['start'] as int),
        ),
    ],
  );

  Widget _translation() => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      if (translation case final Future<Json> request)
        Pending(
          request,
          (data) => Semantics(
            liveRegion: true,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text(
                  context.words.readerWordTranslateInto(
                    languageName(context.words, language!),
                  ),
                  15,
                  bold: true,
                  color: muted,
                ),
                gap(6),
                if (data['translation'] case final String label) ...[
                  text(
                    label,
                    22,
                    book: true,
                    bold: true,
                    phone: PhoneText.lead,
                  ),
                  if (data['sentenceTranslation'] case final String sentence)
                    text(sentence, 17, book: true, height: 1.4),
                  gap(8),
                  text(
                    context.words.readerWordTranslatedByAi,
                    13,
                    color: muted,
                  ),
                ] else if (help.needsAccount)
                  NeedsAccount(
                    widget.session,
                    help.untranslated(context.words, data),
                    connected: _translateAgain,
                    task: 'word',
                  )
                else
                  text(help.untranslated(context.words, data), 15),
              ],
            ),
          ),
          retry: () {
            setState(() {
              translation = help.translate(language!);
            });
          },
        )
      else
        text(
          context.words.readerWordPickLanguage,
          16,
          color: muted,
          phone: PhoneText.second,
        ),
      gap(12),
      TextField(
        controller: languageSearch,
        decoration: InputDecoration(
          labelText: context.words.readerWordFindLanguage,
          prefixIcon: const WpGlyph(Icons.search),
        ),
      ),
      gap(10),
      ValueListenableBuilder(
        valueListenable: languageSearch,
        builder: (c, value, _) {
          final term = value.text.trim().toLowerCase();
          final matches = wordLanguages.where(
            (code) =>
                code == term ||
                languageName(context.words, code).toLowerCase().contains(term),
          );
          if (matches.isEmpty) {
            return text(
              context.words.clientNoMatchingLanguages,
              15,
              color: muted,
            );
          }
          return Wrap(
            spacing: 8,
            runSpacing: 4,
            children: [
              for (final item in matches)
                ChoiceChip(
                  label: FitLine(Text(languageName(context.words, item))),
                  selected: language == item,
                  onSelected: (_) => choose(item),
                ),
            ],
          );
        },
      ),
    ],
  );
}

String languageName(ReaderStrings words, String code) => switch (code) {
  'es' => words.readerWordLangEs,
  'fr' => words.readerWordLangFr,
  'de' => words.readerWordLangDe,
  'it' => words.readerWordLangIt,
  'pt' => words.readerWordLangPt,
  'nl' => words.readerWordLangNl,
  'sv' => words.readerWordLangSv,
  'pl' => words.readerWordLangPl,
  'ru' => words.readerWordLangRu,
  'ja' => words.readerWordLangJa,
  'zh' => words.readerWordLangZh,
  'ko' => words.readerWordLangKo,
  'ar' => words.readerWordLangAr,
  'hi' => words.readerWordLangHi,
  _ => words.readerWordLangEn,
};
