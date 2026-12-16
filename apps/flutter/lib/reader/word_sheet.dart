import 'chat/reader_pane.dart';
import 'dart:async';
import 'package:flutter/material.dart';
import 'package:uuid/uuid.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../data/word_lookup.dart';
import '../domain/text_anchor.dart';
import '../kit.dart';
import 'book_search.dart';
import 'components.dart';
import 'library_session.dart';
import 'reading_session.dart';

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
      toast(context, 'Saved ${word.text} to Notebook');
    case 'ask':
      await askFromReading(
        context,
        session,
        book,
        'What does “${word.text}” mean here?',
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

class _Word extends StatefulWidget {
  const _Word(this.lookup, this.session, this.reader);
  final WordLookup lookup;
  final LibrarySession session;
  final ReadingSession reader;
  @override
  State<_Word> createState() => _WordState();
}

class _WordState extends State<_Word> {
  late final definition = widget.lookup.fetch();
  final languageSearch = TextEditingController();
  late String? language =
      wordLanguages.containsKey(widget.reader.look.translateTo)
      ? widget.reader.look.translateTo
      : null;
  Future<Json>? translation;
  int tab = 0;
  bool busy = false;
  String? error;
  Json? result;
  @override
  void initState() {
    super.initState();
    definition.then(
      (data) {
        if (mounted) setState(() => result = data);
      },
      onError: (Object e) {
        if (mounted) setState(() => error = humanError(e));
      },
    );
  }

  @override
  void dispose() {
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
        body: w.savedBody(result),
        chapter: widget.reader.section + 1,
        id: const Uuid().v4(),
      );
      if (mounted) done('saved');
    } catch (e) {
      if (mounted) setState(() => error = humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  void choose(String code) {
    FocusScope.of(context).unfocus();
    languageSearch.clear();
    setState(() {
      if (language != code || translation == null) {
        translation = widget.lookup.fetch(code);
      }
      language = code;
      widget.reader.look.setTranslateTo(code);
    });
  }

  @override
  Widget build(BuildContext context) {
    final data = result;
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
              ),
            ),
            circle(
              'Close word',
              Icons.close,
              () => Navigator.pop(context),
              flat: true,
            ),
          ],
        ),
        gap(10),
        SegmentedButton<int>(
          showSelectedIcon: false,
          segments: const [
            ButtonSegment(value: 0, label: Text('Define')),
            ButtonSegment(value: 1, label: Text('Translate')),
            ButtonSegment(value: 2, label: Text('Mentions')),
          ],
          selected: {tab},
          onSelectionChanged: (v) {
            FocusScope.of(context).unfocus();
            setState(() {
              tab = v.single;
              if (tab == 1 && language != null) {
                translation ??= widget.lookup.fetch(language);
              }
            });
          },
        ),
        gap(14),
        if (error != null)
          Semantics(liveRegion: true, child: text(error!, 16, color: muted)),
        if (tab == 1)
          _translation()
        else if (data == null && error == null)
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
              action('Ask', null, () => done('ask')),
            action(busy ? 'Saving…' : 'Save word', null, save),
            action('Highlight', null, () => done('note'), primary: true),
          ],
        ),
      ],
    );
  }

  Widget _definition(Json data) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      if (data['partOfSpeech'] case final String part)
        text(part, 14, color: muted),
      if (data['definition'] case final String meaning) ...[
        text(meaning, 19, book: true, height: 1.45),
        gap(8),
        text(
          data['definedBy'] == 'dictionary'
              ? 'Server dictionary'
              : 'Defined by your server’s AI',
          13,
          color: muted,
        ),
      ] else
        text(
          data['defineReason'] as String? ??
              (data['needsAccount'] == true
                  ? 'Connect an AI account for definitions.'
                  : 'No definition for this word.'),
          16,
          color: muted,
        ),
    ],
  );

  Widget _mentions(Json data) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      text(
        data['upTo'] == null
            ? 'Start reading to see mentions.'
            : data['count'] == 0
            ? 'No mentions yet.'
            : '${data['count']} mentions · First in chapter ${data['firstChapter']}',
        16,
        color: muted,
      ),
      for (final m in items(data, 'moments'))
        ListTile(
          title: text('Chapter ${m['chapter']}', 14, color: muted),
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
                  'Translate into ${wordLanguages[language]}',
                  15,
                  bold: true,
                  color: muted,
                ),
                gap(6),
                if (data['translation'] case final String label) ...[
                  text(label, 22, book: true, bold: true),
                  if (data['sentenceTranslation'] case final String sentence)
                    text(sentence, 17, book: true, height: 1.4),
                  gap(8),
                  text('Translated by your server’s AI', 13, color: muted),
                ] else
                  text(
                    data['translateReason'] as String? ??
                        'This word couldn’t be translated.',
                    15,
                  ),
              ],
            ),
          ),
          retry: () {
            setState(() {
              translation = widget.lookup.fetch(language);
            });
          },
        )
      else
        text('Pick a language. This device remembers it.', 16, color: muted),
      gap(12),
      TextField(
        controller: languageSearch,
        decoration: const InputDecoration(
          labelText: 'Find a language',
          prefixIcon: Icon(Icons.search),
        ),
      ),
      gap(10),
      ValueListenableBuilder(
        valueListenable: languageSearch,
        builder: (c, value, _) {
          final term = value.text.trim().toLowerCase();
          final matches = wordLanguages.entries.where(
            (e) => e.key == term || e.value.toLowerCase().contains(term),
          );
          if (matches.isEmpty) {
            return text('No matching languages', 15, color: muted);
          }
          return Wrap(
            spacing: 8,
            runSpacing: 4,
            children: [
              for (final item in matches)
                ChoiceChip(
                  label: Text(item.value),
                  selected: language == item.key,
                  onSelected: (_) => choose(item.key),
                ),
            ],
          );
        },
      ),
    ],
  );
}
