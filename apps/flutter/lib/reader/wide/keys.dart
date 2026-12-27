import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/reader_sheet.dart';
import '../destinations.dart';
import '../i18n/language.dart';
import '../primary_bar.dart';
import 'arrows.dart';
import 'find_field.dart';
import 'room.dart';

typedef WideKey = ({
  String name,
  String shown,
  List<ShortcutActivator> keys,
  VoidCallback run,
});

bool get _apple =>
    defaultTargetPlatform == TargetPlatform.iOS ||
    defaultTargetPlatform == TargetPlatform.macOS;

String shownKey(String key) => _apple ? '⌘$key' : 'Ctrl $key';

SingleActivator commandKey(LogicalKeyboardKey key) =>
    SingleActivator(key, control: !_apple, meta: _apple);

class TabKey extends ShortcutActivator {
  const TabKey(this.place, {this.browser = kIsWeb});
  final int place;
  final bool browser;

  static const _digits = [
    PhysicalKeyboardKey.digit1,
    PhysicalKeyboardKey.digit2,
    PhysicalKeyboardKey.digit3,
    PhysicalKeyboardKey.digit4,
    PhysicalKeyboardKey.digit5,
  ];

  String get shown => browser
      ? (_apple ? '⌥${place + 1}' : 'Alt ${place + 1}')
      : shownKey('${place + 1}');

  @override
  bool accepts(KeyEvent event, HardwareKeyboard state) =>
      event is KeyDownEvent &&
      event.physicalKey == _digits[place] &&
      !state.isShiftPressed &&
      state.isAltPressed == browser &&
      state.isMetaPressed == (!browser && _apple) &&
      state.isControlPressed == (!browser && !_apple);

  @override
  String debugDescribeKeys() => shown;
}

class SlashKey extends ShortcutActivator {
  const SlashKey();

  @override
  bool accepts(KeyEvent event, HardwareKeyboard state) =>
      event is KeyDownEvent &&
      event.character == '/' &&
      !state.isMetaPressed &&
      !state.isControlPressed &&
      !state.isAltPressed &&
      !ArrowReach.writing(FocusManager.instance.primaryFocus?.context);

  @override
  String debugDescribeKeys() => '/';
}

List<WideKey> wideKeys(
  BuildContext context,
  PrimaryBar nav, {
  required bool foldable,
}) {
  final words = context.words;
  final tabs = Destination.visible(nav.prefs, phone: true, chats: nav.chats);
  return [
    for (final (place, tab) in tabs.take(5).indexed)
      (
        name: tab.title(words),
        shown: TabKey(place).shown,
        keys: [TabKey(place)],
        run: () => nav.select(tab),
      ),
    if (nav.search case final find?)
      (
        name: words.appTabSearch,
        shown: shownKey('F'),
        keys: [
          commandKey(LogicalKeyboardKey.keyF),
          commandKey(LogicalKeyboardKey.keyK),
        ],
        run: find,
      ),
    if (nav.search case final find?)
      (
        name: words.wideShortcutFilter,
        shown: '/',
        keys: const [SlashKey()],
        run: () {
          if (!FindField.reach()) find();
        },
      ),
    if (foldable)
      (
        name: words.wideShortcutMenu,
        shown: shownKey(r'\'),
        keys: [commandKey(LogicalKeyboardKey.backslash)],
        run: () => foldMenu(context),
      ),
    if (nav.account case final open?)
      (
        name: words.settingsTitle,
        shown: shownKey(','),
        keys: [commandKey(LogicalKeyboardKey.comma)],
        run: open,
      ),
    (
      name: words.wideShortcuts,
      shown: shownKey('/'),
      keys: [commandKey(LogicalKeyboardKey.slash)],
      run: () => unawaited(showShortcuts(context, nav)),
    ),
  ];
}

class WideKeys extends StatefulWidget {
  const WideKeys(
    this.keys, {
    required this.back,
    required this.child,
    super.key,
  });
  final List<WideKey> keys;

  static VoidCallback? listOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<_KeyList>()?.show;

  final VoidCallback back;
  final Widget child;

  @override
  State<WideKeys> createState() => _WideKeysState();
}

class _WideKeysState extends State<WideKeys> {
  final _scope = FocusScopeNode(debugLabel: 'Wide page');
  final _writing = switch (FocusManager.instance.primaryFocus) {
    null || FocusScopeNode() => false,
    _ => true,
  };

  @override
  void initState() {
    super.initState();
    FocusManager.instance.addListener(_listen);
  }

  @override
  void dispose() {
    FocusManager.instance.removeListener(_listen);
    _scope.dispose();
    super.dispose();
  }

  void _listen() {
    final now = FocusManager.instance.primaryFocus;
    final above = now == null || _scope.ancestors.contains(now);
    if (above && mounted && (ModalRoute.of(context)?.isCurrent ?? true)) {
      _scope.requestFocus();
    }
  }

  KeyEventResult _press(FocusNode node, KeyEvent event) =>
      FocusManager.instance.primaryFocus == node && ArrowReach.enter(event)
      ? KeyEventResult.handled
      : KeyEventResult.ignored;

  @override
  Widget build(BuildContext context) => CallbackShortcuts(
    bindings: {
      const SingleActivator(LogicalKeyboardKey.escape): widget.back,
      for (final key in widget.keys)
        for (final press in key.keys) press: key.run,
    },
    child: _KeyList(
      widget.keys.lastOrNull?.run,
      child: FocusScope(
        node: _scope,
        autofocus: !_writing,
        onKeyEvent: _press,
        child: widget.child,
      ),
    ),
  );
}

class _KeyList extends InheritedWidget {
  const _KeyList(this.show, {required super.child});
  final VoidCallback? show;

  @override
  bool updateShouldNotify(_KeyList old) => false;
}

Future<void> showShortcuts(BuildContext context, PrimaryBar nav) {
  final foldable = WideRoom(MediaQuery.sizeOf(context).width).besides;
  return showReaderSheet<void>(
    context: context,
    rounded: true,
    backgroundColor: Tones.of(context).raised,
    constraints: const BoxConstraints(maxWidth: UiSize.sheet),
    builder: (c) {
      final words = c.words;
      return _Shortcuts({
        words.wideShortcutsEverywhere: [
          for (final key in wideKeys(c, nav, foldable: foldable))
            (key.name, key.shown),
          (words.wideShortcutBack, 'Esc'),
        ],
        words.wideShortcutsReading: [
          (words.wideShortcutPages, '←  →'),
          (words.wideShortcutFind, shownKey('F')),
        ],
      });
    },
  );
}

class _Shortcuts extends StatelessWidget {
  const _Shortcuts(this.groups);
  final Map<String, List<(String, String)>> groups;

  @override
  Widget build(BuildContext context) => SafeArea(
    top: false,
    child: SingleChildScrollView(
      padding: const EdgeInsets.fromLTRB(UiEdge.page, 0, UiEdge.page, 24),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          const SheetGrip(),
          gap(10),
          Semantics(
            header: true,
            child: text(
              context.words.wideShortcuts,
              22,
              bold: true,
              phone: PhoneText.heading,
            ),
          ),
          for (final group in groups.entries) ...[
            Padding(
              padding: const EdgeInsets.only(top: 22, bottom: 4),
              child: Semantics(
                header: true,
                child: text(
                  group.key,
                  PhoneText.note.size,
                  weight: FontWeight.w600,
                  color: Tones.of(context).secondary,
                ),
              ),
            ),
            for (final (name, shown) in group.value) _Row(name, shown),
          ],
        ],
      ),
    ),
  );
}

class _Row extends StatelessWidget {
  const _Row(this.name, this.shown);
  final String name, shown;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return MergeSemantics(
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 40),
        child: Row(
          spacing: 16,
          children: [
            Expanded(child: text(name, PhoneText.body.size, tracking: -.3)),
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 4),
              decoration: BoxDecoration(
                color: tone.ink.withValues(alpha: .1),
                borderRadius: BorderRadius.circular(8),
              ),
              child: text(
                shown,
                PhoneText.second.size,
                weight: FontWeight.w500,
                color: tone.secondary,
              ),
            ),
          ],
        ),
      ),
    );
  }
}
