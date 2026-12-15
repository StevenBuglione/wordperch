import '../app/destination.dart';

/// Each value links a review entry, a reference filename stem and a manual task.
const stops = <Destination, (String, String, String)>{
  Destination.libraryPage: (
    'Library',
    'library',
    'Choose a title or change the shelf and sort order.',
  ),
  Destination.find: (
    'Search',
    'find',
    'Try "nroth line" or "a lighthouse last winter".',
  ),
  Destination.author: (
    'Author',
    'author',
    'Browse 58 books, search within them or open a series.',
  ),
  Destination.series: (
    'Series',
    'series',
    'Follow the reading order. Mark Signal Fire as read and undo it.',
  ),
  Destination.fresh: (
    'First visit',
    'fresh',
    'Pick the first book to start reading.',
  ),
  Destination.mix: (
    'Discovery',
    'mix',
    'Explore a collection or change the shelves on Home.',
  ),
  Destination.genre: (
    'Genres & tags',
    'genre',
    'Filter your books by subject or show only saved books.',
  ),
  Destination.collection: (
    'Collection',
    'collection',
    'Explore the collection and save it.',
  ),
  Destination.scan: (
    'Scan a passage',
    'scan',
    'Review the sample text match. The camera stays off.',
  ),
  Destination.audio: (
    'Audiobook',
    'audio',
    'Choose an audio chapter. Playback uses a silent timer.',
  ),
  Destination.podcast: (
    'Podcast',
    'podcast',
    'Choose an episode. Playback uses a silent timer.',
  ),
  Destination.page: (
    'Page reader',
    'page',
    'Read the passage or switch modes.',
  ),
  Destination.listen: (
    'Listen',
    'listen',
    'Open contents and change the narration speed. Audio stays off.',
  ),
  Destination.player: (
    'Player',
    'player',
    'Seek, pause and bookmark the current sample.',
  ),
  Destination.sound: (
    'Playback settings',
    'sound',
    'Change the narrator, speed or sleep timer.',
  ),
  Destination.timer: (
    'Sleep timer',
    'timer',
    'Set the timer or stop at the end of the chapter.',
  ),

  Destination.along: (
    'Read along',
    'along',
    'Play the silent narration to follow the words.',
  ),
  Destination.display: (
    'Display',
    'display',
    'Adjust the text, pivot and progress line.',
  ),
  Destination.queue: (
    'Contents',
    'queue',
    'Jump to a chapter or revisit a bookmark.',
  ),
  Destination.searchBook: (
    'Find in book',
    'search_book',
    'Search for map or key and open the passage.',
  ),
  Destination.bookmarks: (
    'Bookmarks',
    'bookmarks',
    'Bookmark a position or reopen a note.',
  ),
  Destination.xray: (
    'X-Ray',
    'xray',
    'Choose a character and follow the evidence.',
  ),
  Destination.mark: (
    'Select a passage',
    'mark',
    'Highlight a line, translate it or add a note.',
  ),
  Destination.word: ('Dictionary', 'word', 'Save a word and follow mentions.'),
  Destination.translate: (
    'Translate',
    'translate',
    'Change the sample language or keep the translation.',
  ),
  Destination.figure: (
    'Figure',
    'figure',
    'Read the map description and verify its source.',
  ),
  Destination.mentions: (
    'Search by meaning',
    'mentions',
    'Filter the passages through the current chapter.',
  ),
  Destination.evidence: (
    'Evidence',
    'evidence',
    'Check what the source establishes.',
  ),
  Destination.endPage: (
    'Chapter end',
    'end',
    'Return to your place or explore the chapter.',
  ),
};
