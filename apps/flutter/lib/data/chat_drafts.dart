import 'dart:convert';

import '../domain/chat_draft.dart';
import 'api.dart';
import 'offline/storage.dart';

typedef DraftChanged = void Function(String thread, ChatDraft draft);

class ChatDrafts {
  ChatDrafts(this.store, this.owner);

  static final _shared = Expando<ChatDrafts>();
  static ChatDrafts of(Object session, ChatDrafts Function() open) =>
      _shared[session] ??= open();

  final _desks = <DraftChanged>{};
  void follow(DraftChanged desk) => _desks.add(desk);
  void leave(DraftChanged desk) => _desks.remove(desk);

  final QueueStore? store;
  final String owner;
  static const unnamed = ['chat.drafts', 'chat.place'];
  static List<String> keysFor(String owner) => [
    'chat.drafts.$owner',
    'chat.place.$owner',
  ];
  late final _key = keysFor(owner).first, _place = keysFor(owner).last;
  Map<String, ChatDraft> _drafts = const {};
  String? _last, _next;
  final _waiting = <String, ChatDraft>{}, _held = <String, ChatDraft>{};
  Future<void>? _writing;

  Map<String, ChatDraft> get all => {..._drafts, ..._held, ..._waiting};

  static Map<String, ChatDraft> decode(String? raw) {
    if (raw == null) return const {};
    try {
      final saved = jsonDecode(raw);
      if (saved is! Json) return const {};
      return {
        for (final entry in saved.entries)
          entry.key: ?ChatDraft.fromJson(entry.value),
      };
    } on FormatException {
      return const {};
    }
  }

  static String? encode(Map<String, ChatDraft> drafts) => drafts.isEmpty
      ? null
      : jsonEncode({
          for (final entry in drafts.entries) entry.key: entry.value.toJson(),
        });

  Future<ChatDraft?> read(String thread) async {
    final waiting = _waiting[thread] ?? _held[thread];
    if (waiting != null) return waiting.empty ? null : waiting;
    await _access((_) {});
    return _waiting[thread] ?? _drafts[thread];
  }

  Future<String?> place() async {
    await _access((_) {});
    return _next ?? _last;
  }

  Future<void> keep(
    String thread,
    ChatDraft draft, {
    String? place,
    DraftChanged? by,
  }) {
    final now = DateTime.now().millisecondsSinceEpoch;
    final before = all[thread];
    final next = draft.stamped(before, now);
    _waiting
      ..remove(thread)
      ..[thread] = next;
    if (place != null) _next = place;
    if (!next.saysTheSameAs(before)) {
      for (final desk in [..._desks]) {
        if (desk != by) desk(thread, next);
      }
    }
    return _writing ??= _drain().whenComplete(() => _writing = null);
  }

  Future<void> _drain() async {
    while (_waiting.isNotEmpty) {
      final batch = {..._held, ..._waiting};
      final place = _next;
      final kept = await _access((bucket) {
        for (final MapEntry(:key, :value) in batch.entries) {
          _drafts = keepDraft(_drafts, key, value);
        }
        bucket[_key] = encode(_drafts);
        if (place != null) bucket[_place] = _last = place;
      });
      _waiting.removeWhere((key, value) => identical(batch[key], value));
      _held.clear();
      if (!kept) {
        _held.addAll(batch);
      } else if (_next == place) {
        _next = null;
      }
    }
  }

  Future<bool> _access(void Function(Bucket bucket) use) async {
    final storage = store;
    if (storage == null) {
      use({});
      return true;
    }
    try {
      await storage.access([_key, _place, ...unnamed], (bucket) {
        forget(bucket, unnamed);
        _drafts = decode(bucket[_key]);
        _last = bucket[_place];
        use(bucket);
      });
      return true;
    } on Object catch (_) {
      return false;
    }
  }
}
