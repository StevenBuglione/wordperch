import '../../domain/portrait_place.dart';

class Portrait {
  const Portrait(this.file, this.width, this.height, this.maker);
  final String file, maker;
  final int width, height;
  PortraitPlace get place => PortraitPlace.of(width, height);
  double get round => PortraitPlace.roundSize(width, height);
}

class Life {
  const Life({
    this.portrait,
    this.text = '',
    this.years = '',
    this.from = '',
    this.languages = '',
  });
  final Portrait? portrait;
  final String text, years, from, languages;
}

const lives = {
  'Mae Linden': Life(
    years: 'Born 1961',
    from: 'Eastness, England',
    languages: 'English, Danish',
    text:
        'Mae Linden grew up above her family’s chandlery and worked on the '
        'harbour ferries before she wrote about them. Her mysteries are set in '
        'one small port and are told by the people who keep it running: '
        'pilots, clerks, lamplighters.\n\n'
        'She wrote her first novel in a ferry office between sailings. It was '
        'turned down eleven times and has not been out of print since. She '
        'also writes letters, and has published a book of them with the '
        'naturalist Cal West.',
  ),
  'Anthony Trollope': Life(
    portrait: Portrait('anthony-trollope', 404, 648, 'Napoleon Sarony'),
    years: '1815–1882',
    from: 'London, England',
    languages: 'English',
    text:
        'Anthony Trollope wrote forty-seven novels while working for the Post '
        'Office, most of them before breakfast. He is best known for two long '
        'series, one about the clergy of an invented county and one about the '
        'politicians in London.\n\n'
        'He was born in London in 1815. His father failed as a barrister and '
        'then as a farmer, and the family was kept by his mother, Frances, who '
        'began writing at fifty and published more than forty books of her '
        'own. He was unhappy at school and, at nineteen, became a clerk.\n\n'
        'A posting to Ireland in 1841 changed his life. He travelled the '
        'country on horseback, learned to hunt, married Rose Heseltine and '
        'started his first novel. Back in England he helped to bring in the '
        'roadside pillar box.\n\n'
        'The Warden, in 1855, was his first success. Five more books set in '
        'the same county followed, and the last of them closed the series at '
        'the height of his fame. By then he had already begun a second, about '
        'marriage, money and Parliament.\n\n'
        'He paid a servant to wake him at half past five and wrote with his '
        'watch in front of him, two hundred and fifty words every quarter of '
        'an hour. When one novel ended before the time was up, he took a clean '
        'sheet and started the next.\n\n'
        'He stood for Parliament in 1868 and lost, and used the experience in '
        'later books. He travelled to Australia, South Africa and Iceland, and '
        'wrote about most of it.\n\n'
        'He died in London in 1882. His autobiography came out the year after, '
        'and its plain account of hours and earnings hurt his name for a '
        'generation. Readers came back to him in the 1940s and have stayed.',
  ),
  'Thomas Hardy': Life(
    portrait: Portrait('thomas-hardy', 960, 1279, 'Bain News Service'),
    years: '1840–1928',
    from: 'Dorset, England',
    languages: 'English',
    text:
        'Thomas Hardy trained as an architect and wrote about the country he '
        'grew up in, which he called Wessex. After a storm over his last two '
        'novels he gave up fiction, and spent thirty years on poems.',
  ),
  'Charles Darwin': Life(
    portrait: Portrait('charles-darwin', 960, 1263, 'Maull & Fox'),
    years: '1809–1882',
    from: 'Shrewsbury, England',
    languages: 'English',
    text:
        'Charles Darwin sailed round the world at twenty-two as a ship’s '
        'naturalist, and spent the next forty years working out what he had '
        'seen. He wrote for general readers as well as scientists, about coral, '
        'orchids, worms and where species come from.',
  ),
  'Jane Austen': Life(
    portrait: Portrait('jane-austen', 960, 1238, 'Cassandra Austen'),
    years: '1775–1817',
    from: 'Hampshire, England',
    languages: 'English',
    text:
        'Jane Austen published four novels in her lifetime, all without her '
        'name on them. Two more came out after she died at forty-one. She '
        'wrote at a small table in a shared room, and covered the page when '
        'somebody came in.',
  ),
  'Kate Chopin': Life(portrait: Portrait('kate-chopin', 207, 296, '')),
  'Harriet Elizabeth Beecher Stowe': Life(
    years: '1811–1896',
    from: 'Connecticut, United States',
    languages: 'English',
    text:
        'Harriet Beecher Stowe wrote thirty books. The first of her novels '
        'sold three hundred thousand copies in its first year and put slavery '
        'at the centre of public argument.',
  ),
};

const blurbs = {
  'The Wonderful Wizard of Oz':
      'A cyclone lifts a farmhouse out of Kansas and sets it down in a country '
      'of witches and talking scarecrows. Dorothy wants to go home, and '
      'everyone she meets wants something too.',
  'The Return of Sherlock Holmes':
      'Thirteen more cases, set after the ones in the earlier books.',
  'The Turn of the Screw':
      'A young governess takes charge of two children in a lonely country '
      'house, and begins to see people there who should not be.',
  'Hard Times':
      'In a mill town ruled by facts and figures, a schoolmaster raises his '
      'children without stories and lives to see what that costs them.',
  'The Last Light':
      'The lamp at Eastness has burned every night for a hundred years. On the '
      'morning it is found cold, the keeper is missing, his supper is still on '
      'the table, and Mara Quill, who only came to deliver oil, is the last '
      'person known to have seen him.',
  'The River Gate':
      'Somebody is opening the old river gate at night, and by morning there is '
      'one boat fewer in the harbour. Mara has a key that shouldn’t exist and '
      'a friend who knows whose it was. A second case for the ferry clerk who '
      'counts everything twice.',
  'The Salt Road':
      'With the harbour closed for the winter, Mara follows a missing cargo '
      'inland, along a road nobody has used since the salt stopped coming.',
  'Harbour Lights':
      'Ten years on, a letter arrives in the keeper’s handwriting.',
  'The Warden':
      'Septimus Harding is a gentle old clergyman who looks after twelve '
      'pensioners and plays them the cello. When a young reformer asks where '
      'the rest of the money goes, a quiet town takes sides, and the only man '
      'who seems troubled by the answer is Harding himself.',
  'The Second Key':
      'A locksmith on Lantern Street is asked to copy a key that opens nothing '
      'in the house. Then she finds the door.',
  'The White Ridge':
      'A second winter on the mountain, with a smaller team and an older map. '
      'The ridge has never been crossed from the north, and there is a reason '
      'that nobody in the village will say so.',
  'The Voyage of the Beagle':
      'Five years, four continents and one very small ship. Darwin’s own '
      'account of the journey is part travel book, part field notes, by a '
      'young man who is seasick on every page and curious on all of them.',
  'The Awakening':
      'On a summer island off Louisiana, a married woman learns to swim, and '
      'begins to want a life of her own. The book ended its author’s career in '
      '1899 and has been read ever since.',
};
