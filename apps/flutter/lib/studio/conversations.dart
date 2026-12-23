import '../data/api.dart';
import 'chat_preview/answers.dart';
import 'sample_chapter.dart';

class SampleChats {
  SampleChats({this.connected = true}) {
    for (final sample in [
      (
        'maps',
        'Reading a map',
        'How do I compare maps across chapters?',
        'Pick one landmark and track what changes around it. Note who drew each map and what they could have known.',
      ),
      (
        'journal',
        'A reading journal',
        'How should I keep track of a mystery?',
        'Write down what you know, what you suspect and the next detail that would change your mind.',
      ),
      (
        'perspective',
        'Changing perspectives',
        'What makes a narrator unreliable?',
        'Look for moments when what the narrator tells you conflicts with what another character does.',
      ),
    ]) {
      final (id, title, question, answer) = sample;
      _threads[id] = {
        'id': id,
        'title': title,
        'mode': 'ask',
        'choice': choice,
        'pinned': id == 'maps',
        'createdAt': 1742300000000,
        'updatedAt': 1742300000000,
      };
      _messages[id] = [
        {
          'id': '$id-q',
          'role': 'reader',
          'parts': [
            {'type': 'text', 'text': question},
          ],
        },
        {
          'id': '$id-a',
          'role': 'assistant',
          'parts': [
            {'type': 'text', 'text': answer},
          ],
        },
      ];
    }
  }

  static const choice = {'account': 'studio', 'model': 'verse'};
  static const account = {
    'id': 'studio',
    'label': 'Studio',
    'provider': 'example',
    'monogram': 'ST',
    'costLine': 'Simulation · no charges',
    'privacyLine': 'Stays in this tab',
    'models': [
      {
        'id': 'verse',
        'label': 'Verse',
        'description': 'Reading companion',
        'context': 32000,
        'reasoning': true,
      },
      {
        'id': 'swift',
        'label': 'Swift',
        'description': 'Short explanations',
        'context': 16000,
      },
    ],
  };
  static const chatGpt = {
    'id': 'account:codex',
    'provider': 'openai',
    'label': 'ChatGPT',
    'monogram': 'CG',
    'costLine': 'Uses your plan’s limits',
    'privacyLine': 'Sent to OpenAI under your account’s settings',
    'models': [
      {
        'id': 'automatic',
        'label': 'ChatGPT’s choice',
        'description': 'ChatGPT picks the model for your plan.',
      },
    ],
  };
  static final _studying = RegExp(
    'recap|catch me up|who’s who|quiz|pilot',
    caseSensitive: false,
  );
  final bool connected;
  List<dynamic> favorites = [];
  final _threads = <String, Json>{
    'crossing': {
      'id': 'crossing',
      'title': 'The missing bridge',
      'book': 'test',
      'bookTitle': 'The River Gate',
      'mode': 'ask',
      'choice': choice,
      'createdAt': 1742400000000,
      'updatedAt': 1742400000000,
    },
  };
  final _messages = <String, List<Json>>{
    'crossing': [
      {
        'id': 'q',
        'role': 'reader',
        'context': [
          {
            'kind': 'book',
            'book': 'test',
            'label': 'Chapter 1',
            'upToChapter': 1,
          },
        ],
        'parts': [
          {'type': 'text', 'text': 'Why does the old map matter?'},
        ],
      },
      {
        'id': 'a',
        'role': 'assistant',
        'parts': [
          {
            'type': 'text',
            'text':
                'Mara knows the coast by heart. When she sees that the bridge has vanished, she has to choose between a familiar map and what she can see for herself.',
          },
          {
            'type': 'citation',
            'label': 'The River Gate · Chapter 1',
            'chapter': 1,
            'quote':
                'Only the river had changed. It was wider now, and the little bridge had gone.',
          },
        ],
      },
    ],
  };
  int _sequence = 1;

  Object? reply(String method, String path, Json input, List<Json> library) {
    if (path == 'me/ai/models') {
      return {
        'accounts': [
          if (connected) ...[account, chatGpt],
        ],
        'defaults': {if (connected) 'ask': choice},
        'favorites': favorites,
        'recent': [if (connected) choice],
      };
    }
    if (path == 'me/ai/models/favorites') {
      favorites = input['favorites'] as List;
      return {'favorites': favorites};
    }
    if (path == 'me/ai/threads') {
      if (method == 'GET') {
        return {'threads': _threads.values.toList().reversed.toList()};
      }
      final book = library.where((b) => b['id'] == input['book']).firstOrNull;
      final id = 'conversation-${++_sequence}';
      _messages[id] = [];
      return _threads[id] = {
        ...input,
        'id': id,
        'mode': input['mode'] ?? 'ask',
        'title': input['title'] ?? 'New conversation',
        'bookTitle': ?book?['title'],
        'createdAt': 1742400000000 + _sequence,
        'updatedAt': 1742400000000 + _sequence,
      };
    }
    if (!path.startsWith('me/ai/threads/')) return null;
    final id = path.split('/')[3],
        thread = _threads[id],
        messages = _messages[id];
    if (thread == null || messages == null) return null;
    if (method == 'DELETE') {
      _messages.remove(id);
      _threads.remove(id);
      return <String, dynamic>{};
    }
    if (method == 'PATCH') {
      thread.addAll(input);
      return thread;
    }
    if (path.endsWith('/messages')) {
      final q = <String, dynamic>{
        'id': 'q${++_sequence}',
        'role': 'reader',
        'context': input['context'],
        'parts': [
          {'type': 'text', 'text': input['text']},
        ],
      };
      final book = thread['book'] == 'test';
      final question = input['text'] as String? ?? '';
      final study = book && _studying.hasMatch(question)
          ? scriptedAnswer(question, {'id': 'test', 'title': 'The River Gate'})
          : null;
      final cited = study == null ? (book ? riverLine : null) : study.cited;
      messages.addAll([
        q,
        {
          'id': 'a${++_sequence}',
          'role': 'assistant',
          'parts': [
            {
              'type': 'text',
              'text': study != null
                  ? study.body
                  : book
                  ? 'The river has changed since the map was drawn. The missing bridge makes that change impossible for Mara to ignore.'
                  : 'Try comparing what a character remembers with what they see. Save the difference as a question to revisit.',
            },
            if (cited != null)
              {
                'type': 'citation',
                'label': 'The River Gate · Chapter 1',
                'chapter': 1,
                'quote': cited,
              },
          ],
        },
      ]);
      return {'message': q, 'thread': thread};
    }
    return {'thread': thread, 'messages': messages};
  }
}
