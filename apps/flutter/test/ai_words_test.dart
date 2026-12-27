import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/activity.dart';
import 'package:wordperch_playground/reader/chat/chat_words.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/intelligence/activity_words.dart';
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
    String named(ReaderStrings w, String title) => ActivityJob({
      'title': title,
      'kind': 'word',
      'status': 'completed',
    }).title(w);
    expect(named(_en, 'Translate “barge”'), 'Translate “barge”');
    expect(named(_es, 'Translate “barge”'), 'Traducir «barge»');
    expect(named(_es, 'Define “barge”'), 'Definir «barge»');
    expect(named(_es, 'Word'), _es.aiFeatureWords);
    expect(named(_es, 'The barge at dawn'), 'The barge at dawn');
  });

  test('what a model costs is told in Spanish', () {
    const price = r'$0.15 in · $0.6 out per M';
    expect(priced(_en, price), price);
    expect(priced(_es, price), r'$0.15 de entrada · $0.6 de salida por millón');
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
}
