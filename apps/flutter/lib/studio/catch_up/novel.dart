import '../../domain/catch_up.dart';
import 'edition.dart';

final novelReturn = CatchUpBook(
  title: 'Pride and Prejudice',
  author: 'Jane Austen',
  source: 'Project Gutenberg eBook 1342',
  cover: 'assets/welcome/pride-and-prejudice.jpg',
  headings: romanChapters(61),
  percent: 32,
  left: '7 minutes to go',
  stop: 'With many compliments to them,',
  page:
      'Elizabeth was sitting with her mother and sisters, reflecting on what she had heard, and doubting whether she was authorized to mention it, when Sir William Lucas himself appeared, sent by his daughter to announce her engagement to the family. With many compliments to them, and much self-gratulation on the prospect of a connection between the houses, he unfolded the matter,—to an audience not merely wondering, but incredulous; for Mrs. Bennet, with more perseverance than politeness, protested he must be entirely mistaken; and Lydia, always unguarded and often uncivil, boisterously exclaimed,—\n\n“Good Lord! Sir William, how can you tell such a story? Do not you know that Mr. Collins wants to marry Lizzy?”',
  story: const CatchUp(
    chapter: 23,
    away: 'Six weeks',
    short:
        'Charlotte is marrying Mr. Collins. Elizabeth hasn’t told her family.',
    now:
        'Charlotte is marrying Mr. Collins. Elizabeth knows, but her family doesn’t.',
    lastLines: BookLine(
      'Elizabeth was sitting with her mother and sisters, reflecting on what she had heard, and doubting whether she was authorized to mention it, when Sir William Lucas himself appeared, sent by his daughter to announce her engagement to the family.',
      23,
    ),
    open: [
      CatchUpItem(
        'Did Mr. Darcy really wrong Wickham? Elizabeth is sure of it. Jane isn’t.',
        BookLine(
          'It is, in short, impossible for us to conjecture the causes or circumstances which may have alienated them, without actual blame on either side.',
          17,
        ),
      ),
      CatchUpItem(
        'Will Bingley come back? Jane doubts it. Elizabeth blames his sister.',
        BookLine(
          'She follows him to town in the hope of keeping him there, and tries to persuade you that he does not care about you.',
          21,
        ),
      ),
    ],
    present: [
      CatchUpItem(
        'Charlotte’s father',
        BookLine(
          'Sir William Lucas himself appeared, sent by his daughter to announce her engagement to the family.',
          23,
        ),
        name: 'Sir William',
      ),
      CatchUpItem(
        'Wanted Mr. Collins for Elizabeth, who refused him',
        BookLine(
          'Your mother will never see you again if you do not marry Mr. Collins, and I will never see you again if you do.',
          20,
        ),
        name: 'Mrs. Bennet',
      ),
    ],
    path: [
      CatchUpItem(
        'Wickham says Mr. Darcy ruined his prospects',
        BookLine('His behaviour to myself has been scandalous', 16),
      ),
      CatchUpItem(
        'Elizabeth dances with Mr. Darcy at Netherfield',
        BookLine('It is your turn to say something now, Mr. Darcy.', 18),
      ),
      CatchUpItem(
        'Mr. Collins proposes, and Elizabeth refuses',
        BookLine(
          'You could not make me happy, and I am convinced that I am the last woman in the world who would make you so.',
          19,
        ),
      ),
      CatchUpItem(
        'The Bingleys leave for London',
        BookLine(
          'The whole party have left Netherfield by this time, and are on their way to town; and without any intention of coming back again.',
          21,
        ),
      ),
      CatchUpItem(
        'Charlotte says yes to Mr. Collins',
        BookLine(
          'I am not romantic, you know. I never was. I ask only a comfortable home;',
          22,
        ),
      ),
    ],
    marked: [
      BookLine(
        'From this day you must be a stranger to one of your parents.',
        20,
      ),
      BookLine(
        'I am not romantic, you know. I never was. I ask only a comfortable home;',
        22,
      ),
    ],
    notes: [BookLine('He tells a stranger all this on the first evening?', 16)],
  ),
);
