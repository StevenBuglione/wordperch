import '../front/books.dart';

enum Coming { sending, paused, checking, added, asking, failed }

class Told {
  const Told(this.before, [this.place = '', this.after = '']);
  final String before, place, after;
  String get whole => '$before$place$after';
}

class Choice {
  const Choice(this.name, this.note, this.covers);
  final String name, note;
  final List<FrontBook> covers;
}

enum About { book, series, author }

class Question {
  const Question(
    this.about,
    this.ask,
    this.clue,
    this.choices, {
    this.typed = '',
    this.found = const [],
  });
  final About about;
  final String ask, clue, typed;
  final List<Choice> choices, found;
}

class Arrival {
  const Arrival(
    this.stage, {
    required this.file,
    this.book,
    this.told,
    this.part = 0,
    this.weight = '',
    this.undo = false,
    this.onlyYou = false,
    this.elsewhere = false,
    this.again = false,
    this.question,
  });
  final Coming stage;
  final String file, weight;
  final FrontBook? book;
  final Told? told;
  final double part;
  final bool undo, onlyYou, elsewhere, again;
  final Question? question;

  String get name => file.replaceFirst(RegExp(r'\.[a-z0-9]{3,4}$'), '');
  bool get readable => stage == Coming.added || stage == Coming.asking;
  bool get moving => stage == Coming.sending || stage == Coming.paused;
}
