import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/browse.dart' show GroupType;
import '../../data/catalog.dart';
import '../../domain/arrival.dart';
import '../../domain/book_facts.dart';
import '../../domain/own_cover.dart';
import '../components.dart' show humanError, toast;
import '../i18n/language.dart';
import '../i18n/language_names.dart';

class Said {
  const Said(this.before, {this.place = '', this.after = '', this.leads});
  final String before, place, after;
  final ({GroupType type, String id})? leads;
  String get whole => '$before$place$after';
}

const _mark = '\u0001';

Said _around(String sentence, String place, GroupType type, String? id) {
  final parts = sentence.split(_mark);
  return Said(
    parts.first,
    place: place,
    after: parts.skip(1).join(),
    leads: id == null ? null : (type: type, id: id),
  );
}

Said _fitted(ReaderStrings words, Arrival arrival, FitChange change) {
  final number = change.number;
  return switch (change.kind) {
    FitKind.series => _around(
      number == null
          ? words.addingToSeries(_mark)
          : words.addingToSeriesNumber(_mark, volume(number)),
      change.name,
      GroupType.series,
      change.id,
    ),
    FitKind.author => _around(
      words.addingToAuthor(_mark),
      change.name,
      GroupType.author,
      change.id,
    ),
    FitKind.edition => Said(
      words.addingToEdition(arrival.book?.format.toUpperCase() ?? ''),
    ),
  };
}

String _problem(ReaderStrings words, ArrivalProblem? problem, int most) =>
    switch (problem) {
      ArrivalProblem.unsupported => words.addingProblemUnsupported,
      ArrivalProblem.protected => words.addingProblemProtected,
      ArrivalProblem.damaged => words.addingProblemDamaged,
      ArrivalProblem.empty => words.addingProblemEmpty,
      ArrivalProblem.chapterTooLong => words.addingProblemChapterTooLong,
      ArrivalProblem.changed => words.addingProblemChanged,
      ArrivalProblem.noSpace => words.addingProblemNoSpace,
      ArrivalProblem.tooLarge => words.addingProblemTooLarge(
        most ~/ (1024 * 1024),
      ),
      ArrivalProblem.notAllowed => words.addingProblemNotAllowed,
      ArrivalProblem.server || null => words.addingProblemServer,
    };

Said? said(BuildContext context, Arrival arrival, AddingLimits limits) {
  final words = context.words;
  return switch (arrival.stage) {
    ArrivalStage.waiting || ArrivalStage.sending => null,
    ArrivalStage.paused => Said(words.addingAway),
    ArrivalStage.needsFile => Said(words.addingChooseAgain),
    ArrivalStage.checking => Said(words.addingChecking),
    ArrivalStage.alreadyThere => Said(words.addingAlreadyThere),
    ArrivalStage.failed => Said(_problem(words, arrival.problem, limits.bytes)),
    ArrivalStage.added => switch (arrival.fit?.told) {
      final change? => _fitted(words, arrival, change),
      null => Said(words.addingOnShelf),
    },
  };
}

typedef Asked = ({String ask, String clue});

Asked asked(ReaderStrings words, Arrival arrival, BookQuestion question) {
  final book = arrival.book!;
  final whose = book.author.isEmpty
      ? book.title
      : words.addingBookBy(book.title, book.author);
  final count = question.choices.length;
  return switch (question.about) {
    QuestionAbout.book => (
      ask: question.single ? words.addingAskOneBook : words.addingAskBook,
      clue: whose,
    ),
    QuestionAbout.series => (ask: words.addingAskSeries, clue: whose),
    QuestionAbout.author when question.single => (
      ask: words.addingAskOneAuthor(arrival.subject),
      clue: whose,
    ),
    QuestionAbout.author => (
      ask: words.addingAskAuthor(arrival.subject),
      clue: count == 2
          ? words.addingTwoWriters
          : words.addingWritersCouldBe(count, count),
    ),
  };
}

Asked wanted(ReaderStrings words, Arrival arrival, BookQuestion question) =>
    question.about == QuestionAbout.author
    ? (
        ask: words.addingFindAuthor(arrival.subject),
        clue: words.addingFindAuthorWhere,
      )
    : (ask: words.addingFindBook, clue: words.addingFindBookWhere);

String noneOf(ReaderStrings words, BookQuestion question) =>
    switch (question.about) {
      QuestionAbout.book when question.single => words.addingAnotherBook,
      QuestionAbout.book => words.addingNoneOfThese,
      QuestionAbout.series => words.addingOnItsOwn,
      QuestionAbout.author => words.addingSomeoneElse,
    };

CoverRef coverOf(NewBook book) => CoverRef(
  id: book.id,
  title: book.title,
  author: book.author.isEmpty ? null : book.author,
  drawn: !book.cover,
);

String originOf(ReaderStrings words, BookFact fact) => switch (fact.origin) {
  FactOrigin.file => words.addingFromFile,
  FactOrigin.person when fact.yours => words.addingFromYou,
  FactOrigin.person => words.addingFromSomeone,
  FactOrigin.library => words.addingFromLibrary,
  FactOrigin.source ||
  FactOrigin.connection => words.addingFromSource(fact.source ?? 'WordPerch'),
};

String coverUnder(ReaderStrings words, OwnCover own) => switch (own.origin) {
  CoverOrigin.file => words.addingFromFile,
  CoverOrigin.none => words.addingCoverDrawn,
  CoverOrigin.library ||
  CoverOrigin.source => words.addingFromSource(own.from ?? 'WordPerch'),
};

String coverFrom(ReaderStrings words, OwnCover own) => switch (own) {
  OwnCover(drawn: true) => words.addingCoverDrawn,
  OwnCover(chosen: true, yours: true) => words.addingCoverYours,
  OwnCover(chosen: true) => words.addingFromSomeone,
  _ => coverUnder(words, own),
};

String coverBack(ReaderStrings words, OwnCover own) => switch (own.origin) {
  CoverOrigin.file => words.addingCoverBackToFile,
  CoverOrigin.none => words.addingCoverBackToDrawn,
  CoverOrigin.library ||
  CoverOrigin.source => words.addingCoverBackTo(own.from ?? 'WordPerch'),
};

String factLabel(ReaderStrings words, String field) => switch (field) {
  'title' => words.addingFactTitle,
  'authors' => words.addingFactAuthor,
  'series' => words.libraryBookFactSeries,
  'description' => words.addingFactAbout,
  'date' => words.libraryBookFactPublished,
  'publisher' => words.addingFactPublisher,
  'language' => words.libraryBookFactLanguage,
  'isbn' || 'doi' => field.toUpperCase(),
  '' => '',
  _ => '${field[0].toUpperCase()}${field.substring(1).replaceAll('_', ' ')}',
};

final _date = RegExp(r'^(\d{4})(-\d\d){0,2}$');

String factShown(ReaderStrings words, BookFact fact) => switch (fact.field) {
  'language' =>
    languageNames(words)[fact.words.toLowerCase().split('-').first] ??
        fact.words,
  'date' => _date.firstMatch(fact.words)?[1] ?? fact.words,
  _ => fact.words,
};

String addingProblem(BuildContext context, Object error) {
  final words = context.words;
  return switch (error) {
    ApiFailure(code: 'book_joined') => words.addingCantBePrivate,
    ApiFailure(code: 'book_already_shared') => words.addingAlreadyShared,
    ApiFailure(code: 'sharing_denied') => words.addingCantShare,
    ApiFailure(code: 'question_changed' || 'nothing_to_undo') =>
      words.addingMovedOn,
    ApiFailure(code: 'invalid_cover' || 'request_too_large') =>
      words.libraryPictureRefused,
    ApiFailure(code: 'invalid_metadata' || 'invalid_answer') =>
      words.addingCantKeep,
    _ => humanError(error),
  };
}

Future<String?> problemIn(
  BuildContext context,
  Future<void> Function() work,
) async {
  try {
    await work();
    return null;
  } on Object catch (error) {
    return context.mounted ? addingProblem(context, error) : '';
  }
}

Future<bool> attempt(BuildContext context, Future<void> Function() work) async {
  try {
    await work();
    return true;
  } on Object catch (error) {
    if (context.mounted) toast(context, addingProblem(context, error));
    return false;
  }
}
