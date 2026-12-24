import '../../domain/catch_up.dart';
import '../../domain/catch_up_words.dart';
import '../chat_preview/answered.dart';

const chatLines = [
  BookLine('I ask only a comfortable home;', 22),
  BookLine(
    'it was the only honourable provision for well-educated young women of small fortune,',
    22,
  ),
];

final AnsweredChat chatAboutCharlotte = (
  id: 'charlotte',
  question: 'Why did Charlotte say yes to him?',
  parts: [
    {
      'type': 'text',
      'text':
          'For a home of her own. She tells Elizabeth that she was never romantic and only wants to be comfortable. [1]\n\n'
          'She also knows what the choice is. For a woman with little money, marriage is the one respectable way to be provided for. [2]',
    },
    for (final (i, line) in chatLines.indexed)
      {
        'type': 'citation',
        'label': 'Chapter ${line.chapter}',
        'chapter': line.chapter,
        'quote': line.words,
        'n': i + 1,
      },
    {
      'type': 'followups',
      'items': [
        'What does Elizabeth think of it?',
        const CatchUpWords().testMe,
      ],
    },
  ],
);
