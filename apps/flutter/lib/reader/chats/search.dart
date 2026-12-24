import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/chat_shelf.dart';
import '../../kit.dart';
import '../../ui/riding_title.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'actions.dart';
import 'cover.dart';
import 'line.dart';
import 'rooms.dart';
import 'words.dart';

class ChatSearch extends ChangeNotifier {
  ChatSearch(this.rooms) {
    field.addListener(_typed);
    rooms.addListener(_again);
  }
  final ChatRooms rooms;
  final field = TextEditingController();
  final focus = FocusNode(debugLabel: 'Search chats');
  Timer? _pause;
  int _turn = 0;
  bool open = false, looking = false, _closed = false;
  String words = '';
  List<SavedChat> _far = const [];

  List<SavedChat> get found {
    final kept = {
      for (final chat in rooms.chats ?? <SavedChat>[]) chat.id: chat,
    };
    final near = [
      for (final chat in kept.values)
        if (chat.matches(words)) chat,
    ];
    final far = [
      for (final chat in _far)
        if (kept.containsKey(chat.id)) chat,
    ];
    final ids = {for (final chat in far) chat.id};
    return [
      ...far,
      for (final chat in near)
        if (!ids.contains(chat.id)) chat,
    ]..sort((a, b) => b.at.compareTo(a.at));
  }

  void _again() {
    if (open && words.isNotEmpty) notifyListeners();
  }

  void _typed() {
    final next = field.text.trim();
    if (next == words) return;
    words = next;
    _pause?.cancel();
    looking = next.isNotEmpty;
    if (next.isEmpty) {
      _turn++;
      _far = const [];
    } else {
      _pause = Timer(
        const Duration(milliseconds: 220),
        () => unawaited(_look()),
      );
    }
    notifyListeners();
  }

  Future<void> _look() async {
    final turn = ++_turn;
    try {
      final rows = await rooms.find(words);
      if (_closed || turn != _turn) return;
      _far = rows;
    } on Object catch (_) {
      if (_closed || turn != _turn) return;
      _far = const [];
    }
    looking = false;
    notifyListeners();
  }

  void start() {
    open = true;
    notifyListeners();
    focus.requestFocus();
  }

  void stop() {
    open = false;
    focus.unfocus();
    field.clear();
    notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    _pause?.cancel();
    rooms.removeListener(_again);
    field.dispose();
    focus.dispose();
    super.dispose();
  }
}

class ChatSearchBar extends StatelessWidget {
  const ChatSearchBar(
    this.search, {
    required this.title,
    required this.enabled,
    required this.fresh,
    super.key,
  });
  final ChatSearch search;
  final Widget title;
  final bool enabled;
  final VoidCallback fresh;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => TweenAnimationBuilder<double>(
      tween: Tween(end: search.open ? 1 : 0),
      duration: motion(context, 380),
      curve: const Cubic(.3, .8, .2, 1),
      builder: (context, t, _) {
        final w = context.words;
        final full = box.maxWidth - 56;
        return SizedBox(
          height: 48,
          child: GlassGroup(
            child: Stack(
              children: [
                if (t < 1)
                  PositionedDirectional(
                    start: 0,
                    end: enabled ? 116 : 60,
                    top: 0,
                    bottom: 0,
                    child: Opacity(
                      opacity: (1 - t * 2.4).clamp(0.0, 1.0),
                      child: Align(
                        alignment: AlignmentDirectional.centerStart,
                        child: FittedBox(
                          fit: BoxFit.scaleDown,
                          child: RidingTitle(
                            hold: t,
                            Semantics(header: true, child: title),
                          ),
                        ),
                      ),
                    ),
                  ),
                if (t < 1)
                  Positioned.fill(
                    child: Opacity(
                      opacity: (1 - t * 2.4).clamp(0.0, 1.0),
                      child: Padding(
                        padding: const EdgeInsets.symmetric(horizontal: 116),
                        child: Center(
                          child: SettledTitle(
                            hold: t,
                            BarTitle(
                              text(
                                w.appTabChats,
                                17,
                                weight: FontWeight.w600,
                                lines: 1,
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                if (enabled)
                  PositionedDirectional(
                    end: 56,
                    top: 0,
                    width: 48 + (full - 48) * t,
                    height: 48,
                    child: GlassSurface(
                      child: Material(
                        type: MaterialType.transparency,
                        child: t == 0
                            ? circle(
                                w.aiChatsSearch,
                                Icons.search,
                                search.start,
                                flat: true,
                                size: 48,
                              )
                            : _field(context, t),
                      ),
                    ),
                  ),
                PositionedDirectional(
                  end: 0,
                  top: 0,
                  child: GlassSurface(
                    child: AnimatedSwitcher(
                      duration: motion(context, 200),
                      child: search.open
                          ? circle(
                              w.commonClose,
                              Icons.close,
                              search.stop,
                              flat: true,
                              size: 48,
                            )
                          : circle(
                              w.composerFresh,
                              Icons.edit_square,
                              fresh,
                              flat: true,
                              size: 48,
                            ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        );
      },
    ),
  );

  Widget _field(BuildContext context, double t) {
    final tone = Tones.of(context);
    return Row(
      children: [
        SizedBox(
          width: 46,
          child: Center(
            child: WpGlyph(Icons.search, size: 20, color: tone.ink),
          ),
        ),
        Expanded(
          child: Opacity(
            opacity: ((t - .4) / .6).clamp(0.0, 1.0),
            child: MediaQuery.withClampedTextScaling(
              maxScaleFactor: 1.4,
              child: TextField(
                controller: search.field,
                focusNode: search.focus,
                autocorrect: false,
                textInputAction: TextInputAction.search,
                inputFormatters: [LengthLimitingTextInputFormatter(100)],
                style: type(17, color: tone.ink, tracking: -.2),
                onSubmitted: (_) => search.focus.unfocus(),
                decoration: InputDecoration(
                  isCollapsed: true,
                  filled: false,
                  border: InputBorder.none,
                  hintText: context.words.aiChatsSearch,
                  hintStyle: type(
                    17,
                    color: GlassSurface.quiet(context, tone.secondary),
                    tracking: -.2,
                  ),
                ),
              ),
            ),
          ),
        ),
        gap(14),
      ],
    );
  }
}

class FoundChats extends StatelessWidget {
  const FoundChats(
    this.rooms,
    this.search, {
    required this.now,
    required this.opened,
    required this.open,
    super.key,
  });
  final ChatRooms rooms;
  final ChatSearch search;
  final DateTime now;
  final ValueNotifier<Object?> opened;
  final ValueChanged<SavedChat> open;

  @override
  Widget build(BuildContext context) {
    final found = search.found;
    if (found.isEmpty) {
      if (search.looking) {
        return const SliverToBoxAdapter(child: SizedBox.shrink());
      }
      return SliverToBoxAdapter(
        child: Padding(
          padding: const EdgeInsets.fromLTRB(36, 96, 36, 0),
          child: Semantics(
            liveRegion: true,
            child: Column(
              spacing: 8,
              children: [
                text(
                  context.words.aiChatsNoneFound(search.words),
                  21,
                  weight: FontWeight.w700,
                  tracking: -.4,
                  align: TextAlign.center,
                ),
                text(
                  context.words.aiChatsNoneFoundBody,
                  16,
                  color: Tones.of(context).coverCaption,
                  align: TextAlign.center,
                ),
              ],
            ),
          ),
        ),
      );
    }
    return SliverPadding(
      padding: const EdgeInsets.symmetric(horizontal: 20),
      sliver: SliverList.builder(
        itemCount: found.length,
        itemBuilder: (context, i) {
          final chat = found[i];
          return ChatActions(
            rooms,
            chat,
            key: ValueKey(chat.id),
            open: () => open(chat),
            opened: opened,
            label: ChatLine.label(context, chat, now),
            child: ChatTile(rooms, chat, now, words: search.words),
          );
        },
      ),
    );
  }
}

class ChatTile extends StatelessWidget {
  const ChatTile(this.rooms, this.chat, this.now, {this.words = '', super.key});
  final ChatRooms rooms;
  final SavedChat chat;
  final DateTime now;
  final String words;

  @override
  Widget build(BuildContext context) {
    const width = 46.0;
    final large = largeWords(context);
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 10),
      child: Row(
        spacing: 15,
        crossAxisAlignment: large
            ? CrossAxisAlignment.start
            : CrossAxisAlignment.center,
        children: [
          SizedBox(
            width: width,
            height: width * jacket,
            child: chat.books.isEmpty
                ? Center(
                    child: WpGlyph(
                      Icons.chat_bubble_outline,
                      size: 24,
                      color: Tones.of(context).secondary,
                    ),
                  )
                : CoverFan(rooms.desk.session, chat.books, width),
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 2,
              children: [
                if (chat.books.isNotEmpty)
                  Row(
                    spacing: 10,
                    children: [
                      Expanded(
                        child: text(
                          bookLine(context, chat.books),
                          14,
                          color: muted,
                          lines: 1,
                        ),
                      ),
                      if (!large)
                        text(
                          chatTime(context, chat.at, now),
                          14,
                          color: muted,
                          tracking: -.05,
                          lines: 1,
                        ),
                    ],
                  ),
                ChatLine(chat, now, words: words, timed: chat.books.isEmpty),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
