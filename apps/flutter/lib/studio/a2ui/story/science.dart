const scienceStory = <String, Object?>{
  'author': 'Charles Darwin',
  'progress': '22% read',
  'book': {
    'title': 'On the Origin of Species',
    'sizes': [120, 56, 66, 150],
    'names': [
      'Variation under Domestication',
      'Variation under Nature',
      'Struggle for Existence',
      'Natural Selection',
    ],
    'place': 4,
    'within': .2,
    'since': 2,
    'away': 'Sunday',
    'lastLine':
        'It may be said that natural selection is daily and hourly scrutinising, throughout the world, every variation, even the slightest; rejecting that which is bad, preserving and adding up all that is good.',
  },
  'words':
      'More creatures are born than can live, and Darwin has just named what decides between them.',
  'title': 'From small differences to a law',
  'short':
      'Darwin shows that no two creatures are quite alike. He argues that the struggle to live is everywhere, because every species multiplies too fast. Put together, they give him natural selection.',
  'moments': [
    {
      'id': 'differences',
      'chapter': 2,
      'at': .15,
      'title': 'Small differences count',
      'telling':
          'Other naturalists ignore the little variation between one animal and the next. Darwin says it is where everything starts.',
      'passage':
          'Hence I look at individual differences, though of small interest to the systematist, as of high importance for us.',
      'lit': 'as of high importance for us',
      'who': ['variation'],
    },
    {
      'id': 'increase',
      'chapter': 3,
      'at': .25,
      'title': 'Any species could fill the earth',
      'telling':
          'Left alone, every living thing would multiply without end. Most of what is born must die, so there is always a struggle.',
      'more':
          'He tries it on the elephant, the slowest breeder he knows. Even one pair would have millions of descendants in a few centuries.',
      'passage':
          'There is no exception to the rule that every organic being naturally increases at so high a rate, that if not destroyed, the earth would soon be covered by the progeny of a single pair.',
      'lit': 'the earth would soon be covered by the progeny of a single pair',
      'who': ['increase', 'struggle', 'malthus'],
      'marked': true,
    },
    {
      'id': 'clover',
      'chapter': 3,
      'at': .6,
      'title': 'Cats help the clover grow',
      'telling':
          'Mice rob the nests of humble-bees, and only humble-bees visit red clover. So where cats keep the mice down, there may be more flowers.',
      'more':
          'It is his picture of how closely living things depend on each other, often through links nobody has noticed.',
      'passage':
          'Hence it is quite credible that the presence of a feline animal in large numbers in a district might determine, through the intervention first of mice and then of bees, the frequency of certain flowers in that district!',
      'lit': 'first of mice and then of bees',
      'who': ['struggle', 'newman'],
    },
    {
      'id': 'named',
      'chapter': 4,
      'at': .08,
      'title': 'Natural selection',
      'telling':
          'A useful variation helps its owner survive and is passed on. A harmful one disappears. He gives that a name.',
      'more':
          'The name is borrowed from breeders. They choose which animals to breed from. In nature, the struggle to live does the choosing.',
      'passage':
          'This preservation of favourable variations and the rejection of injurious variations, I call Natural Selection.',
      'lit': 'I call Natural Selection',
      'who': ['selection', 'variation', 'struggle'],
    },
  ],
  'people': [
    {
      'id': 'selection',
      'name': 'Natural selection',
      'kind': 'idea',
      'line':
          'Useful differences are kept and harmful ones are lost, generation after generation.',
      'since': 3,
      'seen': [0, 0, 2, 9],
    },
    {
      'id': 'struggle',
      'name': 'Struggle for existence',
      'short': 'Struggle',
      'kind': 'idea',
      'line':
          'More are born than can survive, so each must compete with others or with its surroundings.',
      'since': 3,
      'seen': [0, 1, 10, 3],
    },
    {
      'id': 'variation',
      'name': 'Variation',
      'kind': 'idea',
      'line':
          'No two of a kind are exactly alike, and many differences are inherited.',
      'since': 1,
      'seen': [9, 10, 2, 5],
    },
    {
      'id': 'increase',
      'name': 'Rate of increase',
      'short': 'Increase',
      'kind': 'idea',
      'line': 'Every species could multiply until it covered the earth.',
      'since': 3,
      'seen': [0, 0, 8, 1],
    },
    {
      'id': 'malthus',
      'name': 'Thomas Malthus',
      'short': 'Malthus',
      'line':
          'His rule that people multiply faster than their food. Darwin applies it to all life.',
      'since': 3,
      'seen': [0, 0, 2, 0],
    },
    {
      'id': 'newman',
      'name': 'Mr. Newman',
      'short': 'Newman',
      'line':
          'He studied humble-bees, and found how many nests the mice destroy.',
      'since': 3,
      'seen': [0, 0, 3, 0],
    },
    {
      'id': 'linnaeus',
      'name': 'Linnaeus',
      'line':
          'He calculated how fast a single plant could multiply, from two seeds a year.',
      'since': 3,
      'seen': [0, 0, 2, 0],
    },
  ],
  'bonds': [
    {
      'from': 'struggle',
      'to': 'increase',
      'there': 'What causes it',
      'back': 'What it leads to',
    },
    {
      'from': 'struggle',
      'to': 'selection',
      'there': 'What it leads to',
      'back': 'What does the choosing',
    },
    {
      'from': 'struggle',
      'to': 'variation',
      'there': 'Decides who has an edge',
      'back': 'Where it matters',
    },
    {
      'from': 'struggle',
      'to': 'newman',
      'there': 'Showed it with bees',
      'back': 'What his bees show',
    },
    {
      'from': 'struggle',
      'to': 'malthus',
      'there': 'Saw it first in people',
      'back': 'Darwin’s wider version',
    },
    {
      'from': 'selection',
      'to': 'variation',
      'there': 'What it works on',
      'back': 'What sorts it',
    },
    {
      'from': 'increase',
      'to': 'linnaeus',
      'there': 'Worked out the numbers',
      'back': 'What he calculated',
    },
    {
      'from': 'increase',
      'to': 'malthus',
      'there': 'Where the idea began',
      'back': 'What he described',
    },
  ],
  'focus': 'struggle',
  'questions': [
    {
      'id': 'order',
      'about': 'How cats, mice and bees decide where clover grows',
      'kind': 'order',
      'prompt': 'How do cats help red clover? Put the steps in order',
      'choices': [
        {'id': 'bees', 'text': 'More bees survive', 'anchor': 'bees'},
        {'id': 'cats', 'text': 'Many cats live nearby', 'anchor': 'feline'},
        {'id': 'flowers', 'text': 'More clover grows', 'anchor': 'flowers'},
        {'id': 'mice', 'text': 'There are fewer mice', 'anchor': 'mice'},
      ],
      'answer': ['cats', 'mice', 'bees', 'flowers'],
      'wrong': ['cats', 'bees', 'mice', 'flowers'],
      'note': 'Mice rob the bees’ nests, so fewer mice means more bees.',
      'passage':
          'Hence it is quite credible that the presence of a feline animal in large numbers in a district might determine, through the intervention first of mice and then of bees, the frequency of certain flowers in that district!',
      'lit': 'first of mice and then of bees',
      'chapter': 3,
      'at': .6,
    },
    {
      'id': 'voice',
      'kind': 'voice',
      'prompt': 'Who worked this out?',
      'line': 'in twenty years there would be a million plants',
      'choices': [
        {'id': 'malthus', 'text': 'Malthus'},
        {'id': 'newman', 'text': 'Newman'},
        {'id': 'linnaeus', 'text': 'Linnaeus'},
      ],
      'answer': ['linnaeus'],
      'wrong': ['malthus'],
      'note': 'Linnaeus started from a plant with only two seeds a year.',
      'passage':
          'Linnaeus has calculated that if an annual plant produced only two seeds—and there is no plant so unproductive as this—and their seedlings next year produced two, and so on, then in twenty years there would be a million plants.',
      'lit': 'in twenty years there would be a million plants',
      'chapter': 3,
      'at': .27,
    },
    {
      'id': 'gap',
      'kind': 'gap',
      'prompt': 'Finish Darwin’s definition',
      'line':
          'This preservation of favourable variations and the rejection of ___ variations, I call Natural Selection.',
      'choices': [
        {'id': 'slight', 'text': 'slight'},
        {'id': 'injurious', 'text': 'injurious'},
        {'id': 'rare', 'text': 'rare'},
      ],
      'answer': ['injurious'],
      'wrong': ['slight'],
      'note': 'Even a slight difference is kept if it is useful.',
      'passage':
          'This preservation of favourable variations and the rejection of injurious variations, I call Natural Selection.',
      'lit': 'the rejection of injurious variations',
      'chapter': 4,
      'at': .08,
    },
    {
      'id': 'place',
      'kind': 'place',
      'prompt': 'Which chapter makes this point?',
      'choices': <Object?>[],
      'answer': ['3'],
      'wrong': ['2'],
      'note': 'It is why he thinks the struggle to live can’t be avoided.',
      'passage':
          'There is no exception to the rule that every organic being naturally increases at so high a rate, that if not destroyed, the earth would soon be covered by the progeny of a single pair.',
      'lit': 'the earth would soon be covered by the progeny of a single pair',
      'chapter': 3,
      'at': .25,
    },
    {
      'id': 'pairs',
      'kind': 'pairs',
      'prompt': 'What does Darwin use to show each point?',
      'choices': [
        {'id': 'a', 'text': 'Even slow breeders could fill the earth'},
        {'id': 'b', 'text': 'Lives are linked in hidden ways'},
        {'id': 'c', 'text': 'Choosing parents changes a breed'},
      ],
      'others': [
        {'id': 'pigeons', 'text': 'Fancy pigeons'},
        {'id': 'elephant', 'text': 'The elephant'},
        {'id': 'clover', 'text': 'Cats and red clover'},
      ],
      'answer': ['elephant', 'clover', 'pigeons'],
      'wrong': ['pigeons', 'clover', 'elephant'],
      'note': 'The elephant breeds more slowly than any animal he knows.',
      'passage':
          'The elephant is reckoned to be the slowest breeder of all known animals, and I have taken some pains to estimate its probable minimum rate of natural increase.',
      'lit': 'the slowest breeder of all known animals',
      'chapter': 3,
      'at': .3,
    },
    {
      'id': 'explain',
      'kind': 'explain',
      'prompt': 'Why must there be a struggle for existence?',
      'choices': [
        {'id': 'many', 'text': 'More are born than can survive'},
        {'id': 'compete', 'text': 'They compete with each other'},
        {'id': 'around', 'text': 'They also face their surroundings'},
      ],
      'answer': ['many', 'compete', 'around'],
      'wrong': ['many', 'compete'],
      'note': 'The struggle is also with the physical conditions of life.',
      'passage':
          'Hence, as more individuals are produced than can possibly survive, there must in every case be a struggle for existence, either one individual with another of the same species, or with the individuals of distinct species, or with the physical conditions of life.',
      'lit': 'with the physical conditions of life',
      'chapter': 3,
      'at': .22,
    },
  ],
  'missed': ['order'],
};
