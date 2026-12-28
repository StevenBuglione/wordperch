import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/test_rounds.dart';
import '../../data/unsent_words.dart';
import '../../domain/catch_up.dart';
import '../../domain/test_me.dart';

enum TellingStep { asks, reads, told, compares }

class TestTurn {
  TestTurn(this.question);
  final TestQuestion question;
  final placed = <String>[];
  TestAnswer? given;
  TellingStep telling = TellingStep.asks;
  String said = '';
  TestJudged? judged;
  bool settled = false;

  bool get right => given?.rightFor(question) ?? false;
  bool get allPlaced => placed.length == question.choices.length;
}

class TestRun extends ChangeNotifier {
  TestRun(this.source, this.book, this.round, {this.unsent})
    : turn = TestTurn(round.questions.first) {
    unawaited(unsent?.clear(_ofBook, except: _ofRound));
  }
  final TestRounds source;
  final String book;
  final TestRound round;
  final UnsentWords? unsent;
  static const longest = 2000;

  final again = <CatchUpItem>[];
  TestTurn turn;
  int at = 0;
  bool _closed = false;
  StreamSubscription<TestJudged>? _judging;

  String get _ofBook => 'test/$book/';
  String get _ofRound => '$_ofBook${round.id}/';
  String get _here => '$_ofRound${turn.question.id}';

  Future<String?> leftUnsent() async =>
      (await unsent?.find(_here, from: const ['']))?.firstOrNull;

  void wrote(String words) {
    if (turn.telling != TellingStep.asks) return;
    unawaited(unsent?.keep(_here, from: const [''], now: [words]));
  }

  bool get ended => at >= round.questions.length;
  bool get last => at == round.questions.length - 1;

  void _tell() {
    if (!_closed) notifyListeners();
  }

  void answer(TestAnswer answer) {
    if (turn.given != null) return;
    turn.given = answer;
    if (!turn.right) {
      if (worthAnotherLook(turn.question) case final item?) again.add(item);
    }
    _tell();
  }

  void settle(TestTurn of) {
    if (of != turn || turn.settled) return;
    turn.settled = true;
    _tell();
  }

  void take(String id) {
    final placed = turn.placed;
    if (turn.given != null) return;
    final had = placed.indexOf(id);
    if (had >= 0) {
      placed.removeRange(had, placed.length);
    } else {
      placed.add(id);
      final left = [
        for (final choice in turn.question.choices)
          if (!placed.contains(choice.id)) choice.id,
      ];
      if (left.length == 1) placed.add(left.single);
    }
    _tell();
  }

  void placedAll() {
    if (turn.allPlaced) answer(TestAnswer.order([...turn.placed]));
  }

  void tell(String words) {
    if (turn.telling != TellingStep.asks) return;
    unawaited(unsent?.drop(_here));
    final cut = words.trim();
    turn.said = cut.length > longest ? cut.substring(0, longest) : cut;
    if (turn.said.isEmpty || !turn.question.judged) return _compare();
    turn.telling = TellingStep.reads;
    _tell();
    _judging = source
        .judge(
          book,
          round: round.id,
          question: turn.question.id,
          said: turn.said,
        )
        .listen(
          _heard,
          onError: (Object _) => _compare(),
          onDone: () {
            if (turn.telling == TellingStep.reads) _compare();
          },
        );
  }

  void _heard(TestJudged found) {
    if (found.state == JudgedState.making) return;
    if (found.state == JudgedState.none ||
        found.covered.isEmpty && found.left.isEmpty) {
      return _compare();
    }
    turn
      ..judged = found
      ..telling = TellingStep.told
      ..settled = true;
    again.addAll(found.left);
    _tell();
  }

  void _compare() {
    if (turn.telling == TellingStep.told) return;
    turn
      ..telling = TellingStep.compares
      ..settled = true;
    _tell();
  }

  void next() {
    if (ended) return;
    unawaited(_judging?.cancel());
    _judging = null;
    at++;
    if (ended) {
      unawaited(unsent?.clear(_ofBook));
    } else {
      turn = TestTurn(round.questions[at]);
    }
    _tell();
  }

  @override
  void dispose() {
    _closed = true;
    unawaited(_judging?.cancel());
    super.dispose();
  }
}
