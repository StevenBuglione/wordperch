import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/reading_models.dart';
import '../data/word_lookup.dart';
import '../kit.dart';
import 'i18n/language.dart';
import 'intelligence/problem_words.dart';

class WordHelp extends ChangeNotifier {
  WordHelp(this.lookup) {
    unawaited(_define());
  }
  final WordLookup lookup;
  late Future<TaskAccount> _account = lookup.account();
  Json? found;
  TaskAccount? account;
  Object? failure;
  bool waiting = true;
  bool _closed = false;

  bool _untranslated = false;

  bool get _private => account?.private ?? false;

  TaskAccount? get defines =>
      _private || !_undefined && !_inDictionary ? account : null;

  TaskAccount? get translates => _private || !_untranslated ? account : null;

  bool get _inDictionary => found?['definedBy'] == 'dictionary';

  bool get _undefined => !waiting && found?['definition'] == null;

  Future<void> _define() async {
    try {
      found = await lookup.onServer();
      _tell();
      account = await _account;
      _tell();
      final model = account?.model;
      if (found?['definition'] == null && model != null && !_closed) {
        found = await lookup.from(model);
      }
    } on Object catch (e) {
      failure = e;
    }
    waiting = false;
    _tell();
  }

  bool get needsAccount => switch (account) {
    (private: false, model: null, connected: _) => true,
    _ => false,
  };

  void again() {
    if (_closed) return;
    _account = lookup.account();
    account = null;
    failure = null;
    waiting = true;
    _tell();
    unawaited(_define());
  }

  Future<Json> translate(String language) async {
    _untranslated = false;
    final model = (await _account).model;
    if (model == null) return const {};
    final reply = await lookup.from(model, language);
    _untranslated = reply['translation'] == null;
    _tell();
    return reply;
  }

  String undefined(ReaderStrings words) => _why(
    words,
    found,
    'define',
    words.readerWordDefineNeedsAccount,
    words.readerWordNoDefinition,
  );

  String untranslated(ReaderStrings words, Json reply) => _why(
    words,
    reply,
    'translate',
    words.readerWordTranslateNeedsAccount,
    words.readerWordNotTranslated,
  );

  String _why(
    ReaderStrings words,
    Json? reply,
    String part,
    String needsAccount,
    String nothing,
  ) => switch (account) {
    (private: false, model: null, connected: _) => needsAccount,
    (private: false, model: _, connected: _) =>
      switch (reply?['${part}Reason']) {
        final String said => told(
          words,
          reply!['${part}Code'] as String?,
          said,
        ),
        _ => nothing,
      },
    _ => nothing,
  };

  void _tell() {
    if (!_closed) notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}

class WordRecipient extends StatelessWidget {
  const WordRecipient(this.account, {super.key});
  final TaskAccount? account;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final line = switch (account) {
      (private: true, model: _, connected: _) => words.readerWordBookPrivate,
      (private: false, :final model?, connected: _) => words.readerWordAnswers(
        model.service,
      ),
      _ => null,
    };
    return line == null
        ? const SizedBox.shrink()
        : Padding(
            padding: const EdgeInsets.only(bottom: 10),
            child: text(
              line,
              14,
              color: Tones.of(context).secondary,
              phone: PhoneText.second,
            ),
          );
  }
}
