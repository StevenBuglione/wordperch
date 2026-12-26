import 'package:uuid/uuid.dart';

import '../domain/reading_models.dart';
import '../domain/text_anchor.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' show WordLocation, WordRequest;

const wordLanguages = [
  'es',
  'fr',
  'de',
  'it',
  'pt',
  'nl',
  'sv',
  'pl',
  'ru',
  'ja',
  'zh',
  'ko',
  'ar',
  'hi',
  'en',
];

class PickedWord {
  const PickedWord._(this.text, this.range);
  final String text;
  final ReadRange range;

  static PickedWord? from(String source, ReadRange selection) {
    if (!validOffsets(source, selection.start, selection.end) ||
        selection.start >= selection.end) {
      return null;
    }
    final match = wordAt(source, selection.start);
    if (match == null || match.word.end - match.word.start > 48) return null;
    if (match.word.end < selection.end &&
        source.substring(match.word.end, selection.end).trim().isNotEmpty) {
      return null;
    }
    return PickedWord._(
      source.substring(match.word.start, match.word.end),
      match.word,
    );
  }

  String savedBody(Json? result) {
    final definition = result?['definition'], part = result?['partOfSpeech'];
    if (definition == null) return '#word';
    return '${part == null ? '' : '($part) '}$definition #word';
  }
}

typedef WordAccount = ({ReadingModel? model, bool private});

class WordLookup {
  WordLookup(
    this.api,
    this.reader,
    this.book,
    this.edition,
    this.href,
    this.word,
  );
  final Api api;
  final String reader, book, edition, href;
  final PickedWord word;
  Future<WordAccount> account() async {
    final state = await ApiCalls(
      api,
    ).readerIntelligence(book: book, reader: reader);
    final private = state.bookPrivate ?? false;
    return (
      private: private,
      model: private ? null : ModelSettings.from(state).answering('word'),
    );
  }

  Future<Json> onServer([String? language]) => _fetch('source', language);

  Future<Json> from(ReadingModel model, [String? language]) =>
      _fetch(model.id, language);

  Future<Json> _fetch(String choice, [String? language]) {
    if (api.isDisplay) {
      throw UnsupportedError('Word lookup requires a reader session');
    }
    if (language != null && !wordLanguages.contains(language)) {
      throw ArgumentError.value(language);
    }
    return api.get(
      Operation.readerWord,
      path: {'id': book},
      reader: reader,
      body: WordRequest(
        word: word.text,
        location: WordLocation(
          edition: edition,
          href: href,
          start: word.range.start,
          end: word.range.end,
        ),
        operationId: const Uuid().v4(),
        choice: choice,
        translateTo: language,
        define: language == null ? null : false,
      ).toJson(),
    );
  }
}
