import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/activity.dart';
import 'package:wordperch_playground/reader/chat/chat_words.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/intelligence/activity_words.dart';
import 'package:wordperch_playground/reader/intelligence/model_words.dart';
import 'package:wordperch_playground/reader/intelligence/problem_words.dart';
import 'package:wordperch_playground/reader/thinking/words.dart';

const _en = ReaderStrings('en'), _es = ReaderStrings('es');

ActivityJob _job(
  String status, {
  String? problem,
  Map<String, Object>? provider,
  Map<String, Object> also = const {},
}) => ActivityJob({
  'id': 'a',
  'kind': 'ask',
  'status': status,
  'startedAt': 1000,
  'finishedAt': 9000,
  'problem': ?problem,
  'provider': ?provider,
  ...also,
});

const _api = '../../crates/http/src/api';

void main() {
  test('activity is told in the reader’s language', () {
    final free = _job(
      'queued',
      provider: {'free': true},
      also: {
        'queue': {'position': 2},
      },
    );
    expect(free.detail(_en, 9000), 'Ask · waiting for the free model, 2 ahead');
    expect(
      free.detail(_es, 9000),
      'Preguntar · esperando al modelo gratuito, 2 por delante',
    );
    final waiting = ActivityList([
      {...free.row, 'finishedAt': null},
    ], 0);
    expect(
      waiting.summary(_en),
      '1 waiting. The free model answers one request at a time.',
    );
    expect(waiting.spoken(_en), '1 AI task waiting');
    expect(_job('stopped').detail(_en, 0), 'Stopped by you · 8 s');
    expect(_job('stopped').detail(_es, 0), 'Detenida por ti · 8 s');
  });

  test('a refusal says where to change it', () {
    final job = _job(
      'refused',
      problem: 'intelligence_limit_spend',
      provider: {'id': 'account:openrouter', 'label': 'OpenRouter'},
    );
    expect(job.fix, JobFix.consent);
    expect(
      job.detail(_en, 0),
      'This could pass today’s spending limit for your OpenRouter key. '
      'Raise it in Settings → AI accounts → OpenRouter',
    );
    expect(job.detail(_es, 0), contains('Ajustes → Cuentas de IA'));
  });

  test('what the server says in English is told in Spanish', () {
    const said = 'Your notebook is full. Nothing was added.';
    final job = _job(
      'failed',
      problem: 'notebook_full',
      also: {
        'error': {'message': said},
      },
    );
    expect(job.detail(_en, 0), said);
    expect(job.detail(_es, 0), _es.aiToldNotesFull);
    expect(told(_es, 'server_error', said), _es.aiToldServer);
    expect(told(_es, 'something_new', said), said);
    expect(told(_es, 'claude_busy', said), _es.aiProblemBusy('Claude'));
    expect(told(_es, null, said), said);
  });

  test('why a review or a word has nothing to show is told in Spanish', () {
    const said = 'Words from the server.';
    for (final (code, spanish) in [
      ('study_highlight_unread', _es.studyHighlightUnread),
      ('study_unread', _es.studyUnread),
      ('study_too_short', _es.studyTooShort),
      ('study_quiz_done', _es.studyQuizDone),
      ('study_quiz_changed', _es.studyQuizChanged),
      ('word_not_synced', _es.readerWordNotSynced),
      ('word_undefined', _es.readerWordUndefined),
      ('word_untranslated', _es.readerWordUntranslated),
    ]) {
      expect(told(_en, code, said), said, reason: code);
      expect(told(_es, code, said), spanish, reason: code);
    }
  });

  test('a job is named in the reader’s language', () {
    String named(ReaderStrings w, String title, {String kind = 'word'}) =>
        ActivityJob({
          'title': title,
          'kind': kind,
          'status': 'completed',
        }).title(w);
    expect(named(_en, 'Translate “barge”'), 'Translate “barge”');
    expect(named(_es, 'Translate “barge”'), 'Traducir «barge»');
    expect(named(_es, 'Define “barge”'), 'Definir «barge»');
    expect(named(_es, 'Word'), _es.aiFeatureWords);
    expect(named(_es, 'The barge at dawn'), 'The barge at dawn');
    for (final (kind, said, spanish) in [
      ('tidy', 'Tidy notes on ', 'Ordenar las notas de '),
      ('tidy', 'One page for ', 'Una sola página para '),
      ('tidy', 'Trying a rule on ', 'Probar una regla en '),
      ('tidy', 'Trying a layout on ', 'Probar un diseño en '),
      ('recap', 'Catch up on ', 'Ponerte al día con '),
      ('quiz', 'Test me on ', 'Ponerte a prueba con '),
    ]) {
      expect(named(_es, '${said}Dracula', kind: kind), '${spanish}Dracula');
      expect(named(_en, '${said}Dracula', kind: kind), '${said}Dracula');
    }
    expect(
      named(_es, 'Finding the place of “Emma”', kind: 'other'),
      'Buscar el lugar de «Emma»',
    );
    expect(
      named(_es, 'Finding out which book “Emma” is', kind: 'other'),
      'Averiguar qué libro es «Emma»',
    );
    expect(
      named(_es, 'Catch up on chapter 3', kind: 'ask'),
      'Catch up on chapter 3',
      reason: 'a question stays in the reader’s own words',
    );
  });

  test('every title the server gives a job has Spanish words', () {
    final given = {
      for (final path in [
        'catch_up/making.rs',
        'test_me/judging.rs',
        'adding/looking/advice/matching.rs',
        'adding/looking/advice/naming.rs',
      ])
        for (final m in RegExp(
          r'title: format!\("([^"]+)"',
        ).allMatches(File('$_api/$path').readAsStringSync()))
          m[1]!.replaceAll('{}', 'Emma'),
      for (final m in RegExp(
        r'&str = "((?:One page|Trying)[^"]+)"',
      ).allMatches(File('$_api/tidying/filing.rs').readAsStringSync()))
        '${m[1]} Emma',
    };
    expect(given, hasLength(7));
    for (final title in given) {
      final job = ActivityJob({'title': title, 'kind': 'tidy'});
      expect(job.title(_es), isNot(title), reason: title);
    }
  });

  test('what a model costs is told in Spanish', () {
    const price = r'$0.15 in · $0.6 out per M';
    expect(priced(_en, price), price);
    expect(priced(_es, price), r'$0,15 de entrada · $0,6 de salida por millón');
    expect(priced(_es, 'Ask the company'), 'Ask the company');
  });

  test('what a model looks at is told in the reader’s language', () {
    const looks = {
      'Reading chapter 3 in “The River Lamp”':
          'Leyendo el capítulo 3 en “The River Lamp”',
      'Looked up Mara in “The River Lamp”': 'Buscó a Mara en “The River Lamp”',
      'Searching “The River Lamp” for “el libro”':
          'Buscando “el libro” en “The River Lamp”',
      'Went over “The River Lamp” up to chapter 4':
          'Repasó “The River Lamp” hasta el capítulo 4',
      'Wrote “People”': 'Escribió «People»',
      'Looked through your notebook': 'Buscó en tu cuaderno',
    };
    for (final MapEntry(key: line, value: spanish) in looks.entries) {
      expect(_en.said(line), line);
      expect(_es.said(line), spanish);
    }
  });

  test('a chat says how it stands and what was sent', () {
    const waiting = {
      'status': 'queued',
      'provider': {'free': true},
      'queue': {'position': 2},
      'startedAt': 0,
    };
    expect(stepsLine(_en, waiting, 0), 'Waiting for the free model, 2 ahead');
    expect(
      stepsLine(_es, waiting, 0),
      'Esperando al modelo gratuito, 2 por delante',
    );
    const writing = {
      'status': 'running',
      'startedAt': 0,
      'steps': [
        {'label': 'Writing'},
      ],
    };
    expect(stepsLine(_en, writing, 65000), 'Writing · 1:05');
    expect(stepsLine(_es, writing, 65000), 'Escribiendo · 1:05');
    const sent = {'passages': 1, 'notes': 2, 'destination': 'Claude'};
    expect(sentLine(_en, sent), '1 passage and 2 notes sent to Claude');
    expect(sentLine(_en, sent, short: true), '3 items sent to Claude');
    expect(
      sentLine(_en, const {'destination': 'Claude'}),
      'Your question sent to Claude',
    );
    const recap = {
      'parts': [
        {
          'type': 'tool_call',
          'tool': 'recap',
          'state': 'done',
          'result': 'Chapters 1–4',
        },
        {'type': 'tool_call', 'tool': 'search_book', 'state': 'done'},
      ],
    };
    expect(lookedUp(_en, recap), 'Read chapters 1–4, searched the book');
    expect(lookedUp(_es, recap), 'Leyó los capítulos 1–4, buscó en el libro');
  });

  test('a model the server names itself is named in the reader’s language', () {
    final kept = {
      "ChatGPT's choice": (
        'ChatGPT’s choice',
        'Lo que elija ChatGPT',
        '../../crates/providers-api/src/catalog.rs',
      ),
      'Home voice': (
        'Home voice',
        'Voz de casa',
        '../../crates/providers/src/remote.rs',
      ),
    };
    for (final MapEntry(:key, value: (english, spanish, source))
        in kept.entries) {
      expect(File(source).readAsStringSync(), contains('"$key"'));
      expect(modelTitle(_en, key), english);
      expect(modelTitle(_es, key), spanish);
      final job = _job('done', provider: {'model': key, 'label': 'ChatGPT'});
      expect(job.ended(_es, '8 s'), contains(spanish));
      final message = {
        'provider': {'model': key, 'label': 'ChatGPT'},
      };
      expect(answerLine(_es, message, null), contains(spanish));
    }
    expect(modelTitle(_es, 'Sonnet 5.6'), 'Sonnet 5.6');
  });
}
