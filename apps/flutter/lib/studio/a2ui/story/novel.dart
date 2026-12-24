const novelStory = <String, Object?>{
  'cover': 'assets/welcome/pride-and-prejudice.jpg',
  'author': 'Jane Austen',
  'progress': '34% read',
  'book': {
    'title': 'Pride and Prejudice',
    'sizes': [
      8, 8, 17, 11, 9, 23, 20, 20, 17, 22, 16, 8, 16, 12, 17, 35, 13, 51, 18, //
      17, 20, 17, 16,
    ],
    'place': 23,
    'within': .12,
    'since': 16,
    'away': 'Sunday',
    'lastLine':
        'Elizabeth was sitting with her mother and sisters, reflecting on what she had heard, and doubting whether she were authorised to mention it, when Sir William Lucas himself appeared.',
  },
  'words':
      'Charlotte has agreed to marry Mr. Collins. Elizabeth knows, and her family is about to hear.',
  'title': 'Two proposals, one yes',
  'short':
      'Mr. Collins proposed to Elizabeth, and she refused him. Bingley left for London, and Jane heard it in a letter. Then Charlotte, of all people, said yes to Mr. Collins.',
  'moments': [
    {
      'id': 'wickham',
      'chapter': 16,
      'at': .45,
      'title': 'Wickham tells his side',
      'where': 'Meryton',
      'telling':
          'Over cards, Wickham tells Elizabeth that Darcy denied him the living he was promised. She believes every word.',
      'more':
          'He says old Mr. Darcy loved him like a son, and that jealousy is behind it all. He also says he would never expose Darcy, having just done so.',
      'passage':
          '“His behaviour to myself has been scandalous; but I verily believe I could forgive him anything and everything, rather than his disappointing the hopes and disgracing the memory of his father.”',
      'lit': 'His behaviour to myself has been scandalous',
      'who': ['wickham', 'elizabeth', 'darcy'],
    },
    {
      'id': 'ball',
      'chapter': 18,
      'at': .3,
      'title': 'A dance with Mr. Darcy',
      'where': 'Netherfield',
      'telling':
          'Wickham stays away from the ball. Darcy asks Elizabeth to dance, and she is too surprised to refuse.',
      'more':
          'She brings up Wickham to test him. Darcy turns cold and says little. By supper, her family has embarrassed her in front of everyone.',
      'passage':
          '“It is your turn to say something now, Mr. Darcy. I talked about the dance, and you ought to make some kind of remark on the size of the room, or the number of couples.”',
      'lit': 'It is your turn to say something now, Mr. Darcy.',
      'who': ['elizabeth', 'darcy'],
    },
    {
      'id': 'proposal',
      'chapter': 19,
      'at': .6,
      'title': 'Mr. Collins proposes',
      'where': 'Longbourn',
      'telling':
          'He lists his reasons for marrying before he gets to his feelings. Elizabeth refuses, and he takes it for modesty.',
      'more':
          'She has to say no again and again. He is sure that ladies always refuse the first time.',
      'passage':
          '“You could not make me happy, and I am convinced that I am the last woman in the world who would make you so.”',
      'lit': 'the last woman in the world who would make you so',
      'who': ['collins', 'elizabeth'],
    },
    {
      'id': 'choice',
      'chapter': 20,
      'at': .35,
      'title': 'Mr. Bennet takes her side',
      'where': 'Longbourn',
      'telling':
          'Mrs. Bennet wants him to make Elizabeth accept. In his library, he does the opposite.',
      'passage':
          '“An unhappy alternative is before you, Elizabeth. From this day you must be a stranger to one of your parents. Your mother will never see you again if you do not marry Mr. Collins, and I will never see you again if you do.”',
      'lit': 'I will never see you again if you do.',
      'who': ['elizabeth', 'collins'],
      'marked': true,
    },
    {
      'id': 'letter',
      'chapter': 21,
      'at': .5,
      'title': 'Netherfield is empty',
      'where': 'Longbourn',
      'telling':
          'A letter from Caroline Bingley tells Jane that the whole party has gone to London. Jane fears it is over.',
      'more':
          'Elizabeth reads it differently. She thinks Caroline wants her brother for Miss Darcy, and is hoping to make it so.',
      'passage':
          '“The whole party have left Netherfield by this time, and are on their way to town; and without any intention of coming back again.”',
      'lit': 'without any intention of coming back again',
      'who': ['jane', 'bingley', 'elizabeth'],
    },
    {
      'id': 'charlotte',
      'chapter': 22,
      'at': .8,
      'title': 'Charlotte says yes',
      'where': 'Lucas Lodge',
      'telling':
          'Mr. Collins slips out early and proposes to Charlotte. She accepts, and tells Elizabeth herself.',
      'more':
          'Charlotte has thought it through. She wants a home of her own, and expects no more from marriage than that.',
      'passage':
          '“I am not romantic, you know; I never was. I ask only a comfortable home.”',
      'lit': 'I ask only a comfortable home',
      'who': ['charlotte', 'collins', 'elizabeth'],
    },
  ],
  'people': [
    {
      'id': 'elizabeth',
      'name': 'Elizabeth Bennet',
      'short': 'Elizabeth',
      'line':
          'The second of five sisters. Quick to judge, and quick to laugh at it.',
      'since': 1,
      'seen': [
        1, 1, 4, 3, 3, 8, 6, 8, 7, 9, 7, 3, 3, 2, 4, 9, 4, 12, 7, 6, 6, 6, 2, //
      ],
    },
    {
      'id': 'charlotte',
      'name': 'Charlotte Lucas',
      'short': 'Charlotte',
      'line':
          'Elizabeth’s closest friend, twenty-seven and practical. She has just agreed to marry Mr. Collins.',
      'since': 3,
      'seen': [
        0, 0, 1, 0, 3, 5, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 2, 1, 9, 2, //
      ],
    },
    {
      'id': 'collins',
      'name': 'Mr. Collins',
      'short': 'Collins',
      'line':
          'The cousin who will inherit Longbourn. He came looking for a wife among the sisters.',
      'since': 13,
      'seen': [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 7, 6, 4, 2, 6, 9, 6, 2, 8, 2, //
      ],
    },
    {
      'id': 'jane',
      'name': 'Jane Bennet',
      'short': 'Jane',
      'line': 'The eldest sister. She thinks well of everyone, even now.',
      'since': 1,
      'seen': [
        1, 0, 3, 5, 2, 4, 7, 5, 3, 1, 3, 3, 1, 0, 2, 1, 4, 4, 0, 1, 8, 1, 1, //
      ],
    },
    {
      'id': 'darcy',
      'name': 'Mr. Darcy',
      'short': 'Darcy',
      'line':
          'Bingley’s proud, wealthy friend. He slighted Elizabeth when they met, and now asks her to dance.',
      'since': 3,
      'seen': [
        0, 0, 5, 3, 3, 8, 2, 6, 5, 9, 7, 3, 0, 0, 2, 9, 4, 10, 0, 0, 2, 0, 0, //
      ],
    },
    {
      'id': 'wickham',
      'name': 'Mr. Wickham',
      'short': 'Wickham',
      'line':
          'A charming officer, new to Meryton. He says Darcy ruined his prospects.',
      'since': 15,
      'seen': [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 10, 5, 7, 0, 0, 2, 0, 0, //
      ],
    },
    {
      'id': 'bingley',
      'name': 'Mr. Bingley',
      'short': 'Bingley',
      'line': 'The cheerful tenant of Netherfield. He has gone to London.',
      'since': 1,
      'seen': [
        4, 3, 7, 6, 3, 5, 3, 5, 7, 7, 4, 2, 0, 0, 1, 1, 2, 6, 0, 0, 6, 0, 2, //
      ],
    },
  ],
  'bonds': [
    {
      'from': 'elizabeth',
      'to': 'charlotte',
      'there': 'Closest friend',
      'back': 'Closest friend, and shocked',
    },
    {
      'from': 'elizabeth',
      'to': 'collins',
      'there': 'She refused him',
      'back': 'Turned him down',
    },
    {
      'from': 'elizabeth',
      'to': 'wickham',
      'there': 'She trusts his story',
      'back': 'Believes him',
    },
    {
      'from': 'elizabeth',
      'to': 'darcy',
      'there': 'She can’t stand him',
      'back': 'Can’t stand him',
    },
    {
      'from': 'elizabeth',
      'to': 'jane',
      'there': 'Her elder sister',
      'back': 'Her sister',
    },
    {
      'from': 'charlotte',
      'to': 'collins',
      'there': 'Engaged to him',
      'back': 'Engaged to her',
      'since': 22,
    },
    {
      'from': 'darcy',
      'to': 'bingley',
      'there': 'His close friend',
      'back': 'His close friend',
    },
    {
      'from': 'darcy',
      'to': 'wickham',
      'there': 'Accuses him',
      'back': 'He blames him',
      'since': 16,
    },
    {
      'from': 'jane',
      'to': 'bingley',
      'there': 'She likes him. He left',
      'back': 'Hoping he’ll return',
    },
  ],
  'focus': 'elizabeth',
  'questions': [
    {
      'id': 'order',
      'kind': 'order',
      'prompt': 'Put these in the order they happened',
      'choices': [
        {
          'id': 'proposal',
          'text': 'Mr. Collins proposes to Elizabeth',
          'chapter': 19,
          'at': .6,
        },
        {
          'id': 'wickham',
          'text': 'Wickham tells his side of the story',
          'chapter': 16,
          'at': .45,
        },
        {
          'id': 'charlotte',
          'text': 'Charlotte says yes to Mr. Collins',
          'chapter': 22,
          'at': .5,
        },
        {
          'id': 'ball',
          'text': 'Elizabeth dances with Mr. Darcy',
          'chapter': 18,
          'at': .3,
        },
      ],
      'answer': ['wickham', 'ball', 'proposal', 'charlotte'],
      'wrong': ['ball', 'wickham', 'proposal', 'charlotte'],
      'note': 'Mr. Collins proposes twice within three days.',
      'passage':
          'The strangeness of Mr. Collins’s making two offers of marriage within three days was nothing in comparison of his being now accepted.',
      'lit': 'two offers of marriage within three days',
      'chapter': 22,
      'at': .85,
    },
    {
      'id': 'voice',
      'kind': 'voice',
      'prompt': 'Who says this?',
      'line': 'I am not romantic, you know; I never was.',
      'choices': [
        {'id': 'jane', 'text': 'Jane'},
        {'id': 'charlotte', 'text': 'Charlotte'},
        {'id': 'elizabeth', 'text': 'Elizabeth'},
      ],
      'answer': ['charlotte'],
      'wrong': ['jane'],
      'note': 'Charlotte says it to explain why she accepted Mr. Collins.',
      'passage':
          '“I see what you are feeling,” replied Charlotte. “You must be surprised, very much surprised—so lately as Mr. Collins was wishing to marry you. But when you have had time to think it over, I hope you will be satisfied with what I have done. I am not romantic, you know; I never was.”',
      'lit': 'I am not romantic, you know; I never was.',
      'chapter': 22,
      'at': .8,
    },
    {
      'id': 'gap',
      'kind': 'gap',
      'prompt': 'Finish Mr. Collins’s line',
      'line':
          'Almost as soon as I entered the house I singled you out as the ___ of my future life.',
      'choices': [
        {'id': 'comfort', 'text': 'comfort'},
        {'id': 'companion', 'text': 'companion'},
        {'id': 'ornament', 'text': 'ornament'},
      ],
      'answer': ['companion'],
      'wrong': ['ornament'],
      'note': 'He then stops to state his reasons for marrying.',
      'passage':
          '“Almost as soon as I entered the house I singled you out as the companion of my future life. But before I am run away with by my feelings on this subject, perhaps it would be advisable for me to state my reasons for marrying.”',
      'lit': 'state my reasons for marrying',
      'chapter': 19,
      'at': .2,
    },
    {
      'id': 'place',
      'about': 'What Mr. Bennet says when Elizabeth refuses Mr. Collins',
      'kind': 'place',
      'prompt': 'Where does Mr. Bennet say this?',
      'choices': <Object?>[],
      'answer': ['20'],
      'wrong': ['17'],
      'note': 'It is his answer to Mrs. Bennet, the morning of the proposal.',
      'passage':
          '“Your mother will never see you again if you do not marry Mr. Collins, and I will never see you again if you do.”',
      'lit': 'I will never see you again if you do.',
      'chapter': 20,
      'at': .35,
    },
    {
      'id': 'pairs',
      'kind': 'pairs',
      'prompt': 'Where do things stand for each of them?',
      'choices': [
        {'id': 'charlotte', 'text': 'Charlotte'},
        {'id': 'bingley', 'text': 'Mr. Bingley'},
        {'id': 'wickham', 'text': 'Mr. Wickham'},
      ],
      'others': [
        {'id': 'gone', 'text': 'Has left for London'},
        {'id': 'engaged', 'text': 'Is engaged to Mr. Collins'},
        {'id': 'blames', 'text': 'Blames Mr. Darcy'},
      ],
      'answer': ['engaged', 'gone', 'blames'],
      'wrong': ['engaged', 'blames', 'gone'],
      'note': 'Caroline’s letter says the whole party has gone.',
      'passage':
          '“The whole party have left Netherfield by this time, and are on their way to town.”',
      'lit': 'left Netherfield by this time',
      'chapter': 21,
      'at': .5,
    },
    {
      'id': 'explain',
      'kind': 'explain',
      'prompt': 'Why does Charlotte accept Mr. Collins?',
      'choices': [
        {'id': 'home', 'text': 'She wants a comfortable home'},
        {'id': 'romance', 'text': 'She was never romantic'},
        {'id': 'chance', 'text': 'She thinks her chances are as good as most'},
      ],
      'answer': ['home', 'romance', 'chance'],
      'wrong': ['home', 'romance'],
      'note': 'She thinks her chance of happiness is as fair as most.',
      'passage':
          '“I am convinced that my chance of happiness with him is as fair as most people can boast on entering the marriage state.”',
      'lit': 'as fair as most people can boast',
      'chapter': 22,
      'at': .82,
    },
  ],
  'missed': ['place'],
};
