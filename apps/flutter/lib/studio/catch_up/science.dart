import '../../domain/catch_up.dart';
import 'edition.dart';

const scienceReturn = CatchUpBook(
  title: 'On the Origin of Species',
  author: 'Charles Darwin',
  source: 'Project Gutenberg eBook 1228, the first edition of 1859',
  headings: [
    'Variation Under Domestication',
    'Variation Under Nature',
    'Struggle for Existence',
    'Natural Selection',
    'Laws of Variation',
    'Difficulties on Theory',
    'Instinct',
    'Hybridism',
    'On the Imperfection of the Geological Record',
    'On the Geological Succession of Organic Beings',
    'Geographical Distribution',
    'Geographical Distribution, continued',
    'Mutual Affinities of Organic Beings',
    'Recapitulation and Conclusion',
  ],
  percent: 17,
  left: '1 hr 25 min to go',
  stop: 'We see nothing of these slow changes',
  page:
      'It may be said that natural selection is daily and hourly scrutinising, throughout the world, every variation, even the slightest; rejecting that which is bad, preserving and adding up all that is good; silently and insensibly working, whenever and wherever opportunity offers, at the improvement of each organic being in relation to its organic and inorganic conditions of life. We see nothing of these slow changes in progress, until the hand of time has marked the long lapse of ages, and then so imperfect is our view into long past geological ages, that we only see that the forms of life are now different from what they formerly were.\n\nAlthough natural selection can act only through and for the good of each being, yet characters and structures, which we are apt to consider as of very trifling importance, may thus be acted on.',
  story: CatchUp(
    chapter: 4,
    away: 'Six weeks',
    ideas: true,
    short: 'Useful differences are kept. Harmful ones are lost.',
    now:
        'In nature, useful differences are kept and harmful ones are lost. Darwin calls this natural selection.',
    lastLines: BookLine(
      'It may be said that natural selection is daily and hourly scrutinising, throughout the world, every variation, even the slightest; rejecting that which is bad, preserving and adding up all that is good;',
      4,
    ),
    open: [
      CatchUpItem(
        'Why is one trait passed on and another not? Darwin says nobody knows.',
        BookLine('The laws governing inheritance are quite unknown;', 1),
      ),
      CatchUpItem(
        'What stops each species from filling the earth? He can’t say exactly.',
        BookLine(
          'What checks the natural tendency of each species to increase in number is most obscure.',
          3,
        ),
      ),
    ],
    present: [
      CatchUpItem(
        'No two are quite alike',
        BookLine(
          'Hence I look at individual differences, though of small interest to the systematist, as of high importance for us,',
          2,
        ),
        name: 'Variation',
      ),
      CatchUpItem(
        'More are born than can live',
        BookLine(
          'Hence, as more individuals are produced than can possibly survive, there must in every case be a struggle for existence,',
          3,
        ),
        name: 'Struggle',
      ),
    ],
    path: [
      CatchUpItem(
        'Small differences are where it starts',
        BookLine(
          'Hence I look at individual differences, though of small interest to the systematist, as of high importance for us,',
          2,
        ),
      ),
      CatchUpItem(
        'Any species could cover the earth',
        BookLine(
          'There is no exception to the rule that every organic being naturally increases at so high a rate, that if not destroyed, the earth would soon be covered by the progeny of a single pair.',
          3,
        ),
      ),
      CatchUpItem(
        'Cats may help the clover grow',
        BookLine(
          'Hence it is quite credible that the presence of a feline animal in large numbers in a district might determine, through the intervention first of mice and then of bees, the frequency of certain flowers in that district!',
          3,
        ),
      ),
      CatchUpItem(
        'Darwin gives it a name',
        BookLine(
          'This preservation of favourable variations and the rejection of injurious variations, I call Natural Selection.',
          4,
        ),
      ),
    ],
    marked: [
      BookLine(
        'the earth would soon be covered by the progeny of a single pair.',
        3,
      ),
    ],
    notes: [BookLine('Ask Sam if gardeners still see this with clover', 3)],
    chapters: [
      'Variation Under Domestication',
      'Variation Under Nature',
      'Struggle for Existence',
    ],
  ),
);
