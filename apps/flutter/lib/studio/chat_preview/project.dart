import '../../domain/chat_memory.dart';
import '../../domain/chat_shelf.dart';
import '../../reader/chats/rooms.dart';
import '../../reader/i18n/language.dart';

class SampleProject extends ChatRoom {
  const SampleProject();

  @override
  Object get key => ('project', 'water');
  @override
  String get name => 'Books about water';
  @override
  String get goal => 'Compare how each one uses the sea';
  @override
  List<ChatVolume> get books => const [
    (id: 'v1', title: 'The Last Light'),
    (id: 'test', title: 'The River Gate'),
    (id: 'v3', title: 'A World of Tides'),
  ];
  @override
  bool holds(SavedChat chat) => const {
    'three-mysteries',
    'lamp',
    'moon',
    'crossing',
    'estuary',
  }.contains(chat.id);
  @override
  String none(ReaderStrings words) =>
      'Chats in this project know about each other and its books.';

  @override
  List<KnownLine> get known => [
    for (final (id, words, thread, title) in const [
      (
        'sea',
        'All three open with someone waiting for the water to change.',
        'three-mysteries',
        'Three mysteries by the water',
      ),
      (
        'tide',
        'You want the real science of tides beside the two stories.',
        'moon',
        'Why there are two tides a day',
      ),
    ])
      KnownLine({
        'id': id,
        'text': words,
        'sources': [
          {'thread': thread, 'title': title},
        ],
      }),
  ];
}
