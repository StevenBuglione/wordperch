const claims = [
  {
    'short': 'Shared family',
    'state': 'held',
    'claim': 'All living things may share one ancestor',
    'since':
        'Darwin only suggested it. Now it’s in your cells: nearly all life reads DNA with the same code.',
    'source':
        'Book: final chapter, 1859. Since: the genetic code, worked out in the 1960s',
  },
  {
    'short': 'Selection',
    'state': 'held',
    'claim': 'Small useful differences add up',
    'since':
        'We can watch it happen. After a drought in 1977, finches on one Galápagos island had measurably bigger beaks.',
    'source':
        'Book: Chapter 4. Since: Peter and Rosemary Grant’s finch studies on Daphne Major',
  },
  {
    'short': 'Missing fossils',
    'state': 'held',
    'claim': 'The gaps are in the record, not in life',
    'since':
        'Two years later, a feathered fossil with teeth and a bony tail turned up in Germany.',
    'source': 'Book: Chapter 9. Since: Archaeopteryx, 1861',
  },
  {
    'short': 'Use and disuse',
    'state': 'revised',
    'claim': 'Habits in one life can pass to the next',
    'since':
        'Darwin admitted the laws of inheritance were unknown. Genes gave a better answer: exercise won’t give your children muscles.',
    'source': 'Book: Chapter 5. Since: Mendel’s work, rediscovered in 1900',
  },
  {
    'short': '300 million years',
    'state': 'dropped',
    'claim': 'One English valley took 300 million years to wear away',
    'since':
        'His sum was badly off, and critics said so. Darwin cut it from the book himself within two years.',
    'source':
        'Book: Chapter 9, first edition only. Gone by the third edition, 1861',
  },
  {
    'short': 'Always slow',
    'state': 'open',
    'claim': 'Nature never makes leaps',
    'since':
        'Change adds up gradually, but does it keep a steady pace? Some fossils show long stillness, then quick bursts.',
    'source': 'Book: Chapter 6. The debate: Eldredge and Gould, 1972',
  },
];

const tyger = [
  {
    'beats': ['*Ty', 'ger_', '*Ty', 'ger,_', '*burn', 'ing_', '*bright,'],
    'rhymes': 1,
  },
  {
    'beats': ['*In_', 'the_', '*for', 'ests_', '*of_', 'the_', '*night;'],
  },
  {
    'beats': ['*What_', 'im', '*mor', 'tal_', '*hand_', 'or_', '*eye,'],
    'rhymes': 3,
    'near': true,
  },
  {
    'beats': [
      'Could_',
      '*frame_',
      'thy_',
      '*fear',
      'ful_',
      '*sym',
      'me',
      '*try?',
    ],
    'odd': true,
  },
];

const renderings = [
  {
    'phrase': 'of many turns',
    'line': 'The man of many turns, who wandered far.',
    'who': 'WordPerch’s own word-for-word version',
  },
  {
    'phrase': 'for wisdom’s various arts',
    'line':
        'The man for wisdom’s various arts renown’d, Long exercised in woes, O Muse! resound;',
    'who': 'Alexander Pope, 1725',
  },
  {
    'phrase': 'so ready at need',
    'line':
        'Tell me, Muse, of that man, so ready at need, who wandered far and wide…',
    'who': 'Butcher and Lang, 1879',
  },
  {
    'phrase': 'ingenious',
    'line':
        'Tell me, O Muse, of that ingenious hero who travelled far and wide…',
    'who': 'Samuel Butler, 1900',
  },
];

const councilVoices = [
  {
    'id': 'thoreau',
    'name': 'Henry David Thoreau',
    'short': 'Thoreau',
    'look': 'hat',
    'color': 0xff7fae6e,
  },
  {
    'id': 'donne',
    'name': 'John Donne',
    'short': 'Donne',
    'look': 'ruff',
    'color': 0xff7d9fd6,
  },
  {
    'id': 'creature',
    'name': 'Frankenstein’s creature',
    'short': 'The creature',
    'look': 'tall',
    'color': 0xffc9885a,
  },
];

const councilTurns = {
  'open': [
    (
      'I never found the companion that was so companionable as solitude.',
      true,
      'Quoted from Walden, “Solitude”',
    ),
    (
      'No man is an island, entire of itself.',
      true,
      'Quoted from Meditation 17',
    ),
    (
      'I am malicious because I am miserable.',
      true,
      'Quoted from Frankenstein, Chapter 17, by Mary Shelley',
    ),
  ],
  'push': [
    (
      'I had three chairs in my house; one for solitude, two for friendship, three for society.',
      true,
      'Quoted from Walden, “Visitors”',
    ),
    (
      'Any man’s death diminishes me, because I am involved in mankind.',
      true,
      'Quoted from Meditation 17',
    ),
    (
      'You chose to be alone. Nobody would have me. Give me one companion, and I’ll leave everyone in peace.',
      false,
      'Imagined reply, based on what he asks for in Chapter 17',
    ),
  ],
};
