import 'dart:async';
import 'package:flutter/foundation.dart';
import 'package:uuid/uuid.dart';
import '../../data/api.dart';
import '../../data/book_questions.dart';
import '../../domain/book_answer.dart';
import '../../domain/study_page.dart';

/// One-shot model selection belongs to the next book question only.
/// Editing the model, revealing a passage or rebuilding must never resubmit.
class BookRound extends ChangeNotifier {
  BookRound(this.remote);
  final BookQuestions remote;
  String? question, previous, choice;
  String? _submitted;
  String? _operation;
  Object? error;
  BookAnswer? answer;
  Json? study;
  bool revealed = true;
  Completer<void>? _pending;
  bool get loading => _pending != null;

  void select(String value) {
    choice = value;
    notifyListeners();
  }

  Future<void> submit(String input) async {
    final line = input.trim();
    if (line.length < 2) return;
    final limit = line.length <= 300
        ? line.length
        : line.codeUnitAt(299) & 0xfc00 == 0xd800
        ? 299
        : 300;
    previous = question;
    question = line.substring(0, limit);
    study = studyIntent(question);
    _submitted = choice;
    choice = null;
    _operation = const Uuid().v4();
    await _send();
  }

  void reveal() {
    revealed = true;
    notifyListeners();
  }

  void _end() {
    _pending?.complete();
    _pending = null;
  }

  void stop() {
    _end();
    notifyListeners();
  }

  Future<void> retry() async {
    if (error != null && !loading) await _send();
  }

  Future<void> original() async {
    if (study == null || study!['resumeOnly'] == true) return;
    study = null;
    await _send();
  }

  Future<void> _send() async {
    _end();
    answer = null;
    error = null;
    revealed = true;
    if (study != null) {
      notifyListeners();
      return;
    }
    final pending = _pending = Completer<void>();
    notifyListeners();
    try {
      final a = await remote.ask(
        question!,
        _operation!,
        pending,
        previous: previous,
        choice: _submitted,
      );
      if (pending != _pending) return;
      answer = a;
      revealed = !a.layout.contains(AnswerBlock.recall);
    } catch (e) {
      if (pending != _pending) return;
      error = e;
    }
    if (_pending == pending) {
      _pending = null;
      notifyListeners();
    }
  }

  @override
  void dispose() {
    _end();
    super.dispose();
  }
}
