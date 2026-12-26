import 'films.dart';
import 'phone_pages.dart';

const _film = {
  'id': 'film-1',
  'kind': 'film',
  'title': 'The Lamp Room',
  'year': 2021,
  'identifiers': <Object>[],
  'copies': 1,
  'trailers': 1,
};

const Map<String, Object> _linked = {
  'me/books/test/screen': {
    'films': [
      {
        'work': 'film-1',
        'kind': 'film',
        'title': 'The Lamp Room',
        'year': 2021,
        'relation': 'adaptation',
        'trailer': true,
        'watchable': true,
        'pictures': <Object>[],
      },
    ],
  },
  'admin/screen/links': {
    'links': [
      {
        'id': 'link-1',
        'about': 'book',
        'relation': 'adaptation',
        'film': _film,
        'suggestions': <Object>[],
      },
    ],
  },
  'admin/screen/films': {
    'films': [_film],
  },
  'admin/video': {
    'sources': [
      {
        'id': 'wordperch-video-files',
        'name': 'Video files',
        'readers': ['owner', 'user'],
        'sections': [
          {
            'id': 'films',
            'name': 'Films',
            'readers': ['owner', 'user'],
          },
          {
            'id': 'grown-ups',
            'name': 'For grown-ups',
            'readers': ['owner'],
          },
        ],
      },
    ],
  },
};

PhonePage _page(String name, [List<String> then = const []]) =>
    PhonePage(name, (tour) async {
      await tour.visit(['book', 'test']);
      await tour.steps(['Details', 'Film or series', ...then]);
    }, replies: _linked);

PhonePage _watch(String name, [List<String> then = const []]) =>
    PhonePage(name, (tour) async {
      await tour.visit(['library']);
      await tour.tap('Films & Series');
      for (final step in then) {
        await tour.tapStarting(step);
      }
    }, replies: FilmServer().replies);

final filmPages = [
  _watch('Films and series'),
  _watch('A film', ['The Lamp Room']),
  _watch('A series', ['The Brass Hour']),
  _page('The film of a book'),
  _page('Find the film of a book', ['Choose another']),
  _page('Type in the film of a book', ['Choose another', 'Type it in']),
  PhonePage(
    'Films and trailers on the server',
    (tour) => tour.visit(['admin', 'video']),
    replies: _linked,
  ),
];
