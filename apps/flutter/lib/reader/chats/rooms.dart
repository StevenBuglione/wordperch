import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/conversations.dart';
import '../../data/offline/platform_store.dart';
import '../../data/offline/storage.dart';
import '../../data/unread_chats.dart';
import '../../domain/chat_memory.dart';
import '../../domain/chat_shelf.dart';
import '../components.dart' show humanError;
import '../composer/desk.dart';
import '../i18n/language.dart';
import 'memory.dart';

abstract class ChatRoom {
  const ChatRoom();
  Object get key;
  String get name;
  List<ChatVolume> get books;
  String? get goal => null;
  bool holds(SavedChat chat);
  List<KnownLine> get known => const [];
  String none(ReaderStrings words);
}

class BookRoom extends ChatRoom {
  const BookRoom(this.id, this.title);
  final String id, title;

  @override
  Object get key => ('book', id);
  @override
  String get name => title;
  @override
  List<ChatVolume> get books => [(id: id, title: title)];
  @override
  bool holds(SavedChat chat) => chat.about(id);
  @override
  String none(ReaderStrings words) => words.aiBookFirst;
}

class ChatRooms extends ChangeNotifier {
  ChatRooms(this.desk) {
    _events = desk.session.activity?.conversation.listen(_heard);
    desk.addListener(_arrived);
    memory.addListener(_publish);
    unawaited(_recall());
  }

  static const undoFor = Duration(seconds: 6);
  static const tellFor = Duration(seconds: 4);

  static const listed = 200;

  final ChatDesk desk;
  late final memory = BookMemory(remote, desk.session.activity?.conversation);
  Conversations get remote => desk.chat.remote;
  StreamSubscription<Json>? _events;
  Timer? _soon, _undoing, _telling;
  int _asked = 0;
  bool _closed = false;

  List<SavedChat>? _loaded;
  late final _kept = UnreadChats(
    desk.session.api.isDisplay ? null : platformStore(),
    ownerKey(desk.session.api.server, desk.session.reader.id, display: false),
  );
  final _unread = <String>{};
  String? watching;
  String? problem, notice;
  bool fromList = false;
  SavedChat? arriving, removed;
  ChatRoom? room;
  String? from;
  bool through = false;
  int _drafts = 0;

  List<SavedChat>? get chats => chatsIn(null);

  int more(String? book, {required int held, required int shown}) {
    if (book == null || (_loaded?.length ?? 0) < listed) return held - shown;
    memory.want(book);
    final hidden = removed?.about(book) ?? false ? 1 : 0;
    final all = (memory.of(book)?.chatCount ?? 0) - hidden;
    return math.max(held, all) - shown;
  }

  List<SavedChat>? chatsIn(ChatRoom? place) => _loaded == null
      ? null
      : [
          ..._begun(switch (place) {
            BookRoom(:final id) => 'book:$id',
            _ => null,
          }),
          for (final chat in _loaded!)
            if (chat.id != removed?.id) _marked(chat),
        ];

  Iterable<SavedChat> _begun(String? held) => [
    for (final MapEntry(:key, :value) in desk.begun.entries)
      if (key != held && key != removed?.id) SavedChat.begun(key, value),
  ]..sort((a, b) => b.at.compareTo(a.at));

  SavedChat _marked(SavedChat chat) {
    final draft = desk.draftOf(chat.id)?.line;
    final unread = _unread.contains(chat.id);
    return draft == null && !unread
        ? chat
        : chat.change(unread: unread ? true : null, draft: draft);
  }

  bool get canReturn =>
      room == null &&
      (removed == null || removed?.id != desk.place) &&
      (from != null || desk.unsent);

  bool get unfinished =>
      room == null &&
      removed?.id != desk.place &&
      desk.draftOf(desk.place) != null;

  void write({bool anew = false}) {
    fromList = true;
    through = !anew && unfinished;
    if (through) return;
    if (removed?.begun ?? false) unawaited(finish());
    desk.fresh();
  }

  void resume() {
    if (room != null) return leave();
    if (removed == null || removed?.id != desk.place) return;
    unawaited(finish());
    desk.renew();
  }

  void depart() {
    from = desk.place;
    through = room == null;
  }

  Future<void> settle() async {
    if (room != null) return;
    final key = from ?? desk.waiting;
    if (key == null || key == desk.place) return;
    await _free();
    if (_closed || room != null) return;
    await desk.back(key);
  }

  bool get offline => desk.offline;

  void _publish() {
    if (!_closed) notifyListeners();
  }

  void _tell(String words) {
    if (_closed) return;
    notice = words;
    _telling?.cancel();
    _telling = Timer(tellFor, () {
      notice = null;
      _publish();
    });
    _publish();
  }

  Future<void> _recall() async {
    final saved = await _kept.read();
    if (_closed || saved.isEmpty) return;
    _unread.addAll(saved);
    _publish();
  }

  void mark(String id, {required bool unread}) {
    final changed = unread ? _unread.add(id) : _unread.remove(id);
    if (!changed) return;
    unawaited(_kept.keep({..._unread}));
    _publish();
  }

  void _compare(Iterable<SavedChat> next) {
    final writing = {
      for (final chat in _loaded ?? const <SavedChat>[])
        if (chat.live) chat.id,
    };
    for (final chat in next) {
      if (writing.contains(chat.id) && !chat.live && watching != chat.id) {
        mark(chat.id, unread: true);
      }
    }
  }

  void _heard(Json event) {
    if (event['type'] == 'message') return;
    if (event['thread'] case final Json row when _loaded != null) {
      final next = SavedChat(row);
      _compare([next]);
      _put(next);
      _publish();
    }
    _soon?.cancel();
    _soon = Timer(const Duration(milliseconds: 140), () => unawaited(load()));
  }

  void _put(SavedChat next) {
    _loaded = [
      for (final chat in _loaded ?? <SavedChat>[])
        if (chat.id != next.id) chat,
      next,
    ]..sort((a, b) => b.at.compareTo(a.at));
  }

  void _arrived() {
    final drafts = Object.hashAll(desk.begun.keys);
    if (_drafts != drafts) {
      _drafts = drafts;
      _publish();
    }
    final waited = arriving;
    if (waited == null || desk.chat.busy) return;
    if (desk.chat.thread?['id'] == waited.id) {
      arriving = null;
      _publish();
    }
  }

  Future<void> load() async {
    final turn = ++_asked;
    try {
      final rows = await remote.history();
      if (rows.length >= listed) {
        if (room case BookRoom(:final id)) {
          final held = {for (final row in rows) row['id']};
          rows.addAll([
            for (final row in await remote.history(book: id))
              if (!held.contains(row['id'])) row,
          ]);
        }
      }
      if (_closed || turn != _asked) return;
      final next = savedChats(rows);
      _compare(next);
      _loaded = next;
      problem = null;
    } on Object catch (error) {
      if (_closed || turn != _asked) return;
      problem = humanError(error);
    }
    _publish();
  }

  Future<List<SavedChat>> find(String words) async => [
    for (final chat in savedChats(await remote.find(words))) _marked(chat),
  ];

  Future<void> _free() async {
    if (!desk.chat.busy) return;
    final done = Completer<void>();
    void look() {
      if (!desk.chat.busy && !done.isCompleted) done.complete();
    }

    desk.addListener(look);
    await done.future;
    if (!_closed) desk.removeListener(look);
  }

  Future<bool> _continue(SavedChat chat) async {
    arriving = null;
    _publish();
    await _free();
    if (_closed || arriving != null) return true;
    desk.writing.value = true;
    await desk.back(chat.id);
    return true;
  }

  Future<bool> open(SavedChat chat) async {
    mark(chat.id, unread: false);
    fromList = true;
    through = false;
    if (chat.begun) return _continue(chat);
    if (desk.chat.thread?['id'] == chat.id && !desk.chat.busy) {
      arriving = null;
      desk.writing.value = true;
      _publish();
      return true;
    }
    arriving = chat;
    _publish();
    await _free();
    if (_closed || arriving?.id != chat.id) return true;
    await desk.open(chat.id);
    if (_closed || arriving != null && arriving?.id != chat.id) return true;
    arriving = null;
    final opened = desk.chat.thread?['id'] == chat.id;
    if (opened) {
      _publish();
    } else {
      _tell(desk.chat.error ?? '');
    }
    return opened;
  }

  void enter(ChatRoom next) {
    room = next;
    through = false;
    if (next case BookRoom(:final id)) {
      memory.watching = id;
      unawaited(memory.load(id));
      if ((_loaded?.length ?? 0) >= listed) unawaited(load());
    }
    seat();
    _publish();
  }

  void seat() {
    switch (room) {
      case final BookRoom next:
        unawaited(_sit(next));
      case null:
        return;
      default:
        desk.fresh();
    }
  }

  Future<void> _sit(BookRoom next) async {
    await _free();
    if (_closed || room != next) return;
    desk.startIn(
      CatalogBook.fromJson({'id': next.id, 'title': next.title, 'library': ''}),
    );
  }

  void leave() {
    if (room == null) return;
    room = null;
    memory.watching = null;
    through = false;
    desk.focus.unfocus();
    unawaited(settle());
    desk.writing.value = false;
    _publish();
  }

  Future<void> rename(SavedChat chat, String title) =>
      _change(chat, chat.change(title: title.trim()), title: title.trim());

  Future<void> pin(SavedChat chat) =>
      _change(chat, chat.change(pinned: !chat.pinned), pinned: !chat.pinned);

  Future<void> _change(
    SavedChat before,
    SavedChat after, {
    String? title,
    bool? pinned,
  }) async {
    _asked++;
    _put(after);
    _publish();
    try {
      await remote.change(before.id, title: title, pinned: pinned);
      if (desk.chat.thread?['id'] == before.id && title != null) {
        desk.chat.thread = {...desk.chat.thread!, 'title': title};
      }
    } on Object catch (error) {
      if (_closed) return;
      _put(before);
      return _tell(humanError(error));
    }
    _publish();
  }

  void remove(SavedChat chat) {
    unawaited(finish());
    removed = chat;
    _undoing = Timer(undoFor, () => unawaited(finish()));
    _publish();
  }

  void undo() {
    _undoing?.cancel();
    removed = null;
    _publish();
  }

  Future<void> finish() async {
    _undoing?.cancel();
    final chat = removed;
    if (chat == null) return;
    _loaded = [
      for (final other in _loaded ?? <SavedChat>[])
        if (other.id != chat.id) other,
    ];
    removed = null;
    if (chat.begun) desk.forget(chat.id);
    _publish();
    if (chat.begun) return;
    try {
      if (from == chat.id) from = null;
      await remote.remove(chat.id);
      if (!_closed) await _forget(chat.id);
    } on Object catch (error) {
      if (_closed) return;
      _put(chat);
      _tell(humanError(error));
    }
  }

  Future<void> _forget(String id) async {
    if (desk.place == id) {
      await _free();
      if (_closed) return;
      through = false;
      desk.renew();
    }
    desk.forget(id);
    _publish();
  }

  @override
  void dispose() {
    _closed = true;
    unawaited(finish());
    _soon?.cancel();
    _telling?.cancel();
    unawaited(_events?.cancel());
    desk.removeListener(_arrived);
    memory
      ..removeListener(_publish)
      ..dispose();
    super.dispose();
  }
}
