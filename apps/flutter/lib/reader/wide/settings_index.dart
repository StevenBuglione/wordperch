import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/clear_top.dart';
import '../../ui/ground.dart';
import '../../ui/hint_ink.dart';
import '../../ui/row_ring.dart';
import '../../ui/top_row.dart';
import '../../ui/whole_label.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../phone_chrome.dart';
import '../settings/pane.dart';
import '../settings/phone_rows.dart';
import '../settings/phone_settings.dart' show SettingsRowLook;
import 'settings.dart';
import 'settings_find.dart';
import 'settings_frame.dart';

class SettingsIndex extends StatefulWidget {
  const SettingsIndex(
    this.title, {
    required this.find,
    required this.menu,
    required this.cards,
    super.key,
  });
  final String title;
  final List<Widget> Function(BuildContext context) menu, cards;
  final List<FoundSetting> Function(String asked) find;

  @override
  State<SettingsIndex> createState() => _SettingsIndexState();
}

class _SettingsIndexState extends State<SettingsIndex> {
  late final _words = SettingsWays.searchOf(context);

  @override
  void initState() {
    super.initState();
    _words.addListener(_typed);
  }

  void _typed() => setState(() {});

  void _first() {
    final asked = _words.text.trim();
    if (asked.isEmpty) return;
    if (widget.find(asked).firstOrNull case final found?) {
      SettingsWays.show(context, found);
    }
  }

  List<Widget>? _found(BuildContext context) {
    final asked = _words.text.trim();
    if (asked.isEmpty) return null;
    final w = context.words, found = widget.find(asked);
    if (found.isEmpty) {
      return [
        Semantics(
          liveRegion: true,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(10, 14, 10, 0),
            child: text(
              w.wideSettingsNone(asked),
              PhoneText.second.size,
              color: muted,
              align: TextAlign.center,
            ),
          ),
        ),
      ];
    }
    return [
      for (final one in found)
        SettingsMenuRow(
          one.name,
          () => SettingsWays.show(context, one),
          subtitle: one.setting == null && one.place == null
              ? null
              : one.row.title(w),
          leading: PreferenceIcon(one.row.name, one.row.icon),
        ),
    ];
  }

  @override
  void dispose() {
    _words.removeListener(_typed);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      SettingsPane.of(context) == null ? _menu(context) : _alone(context);

  Widget _menu(BuildContext context) => GlassSurface(
    radius: UiCorner.menu,
    child: Padding(
      padding: const EdgeInsets.fromLTRB(10, 10, 10, 0),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          const _Leave(),
          const SizedBox(height: 6),
          _Find(_words, _first),
          Expanded(
            child: ListView(
              primary: false,
              padding: const EdgeInsets.only(top: 10, bottom: 12),
              children: _found(context) ?? widget.menu(context),
            ),
          ),
        ],
      ),
    ),
  );

  Widget _alone(BuildContext context) {
    final status = SettingsPane.of(context)!.clock;
    return ToneGround(
      Tones.of(context).canvas,
      child: ClearTop(
        clock: status,
        child: ListView(
          primary: false,
          padding: EdgeInsets.fromLTRB(
            PanePlace.edge,
            status + 6,
            PanePlace.edge,
            PhoneChrome.clearanceOf(context) + 24,
          ),
          children: [
            SizedBox(
              height: TopRow.height(context),
              child: Row(
                children: [
                  Expanded(
                    child: Semantics(
                      header: true,
                      child: PhoneTitle(widget.title, landscape: false),
                    ),
                  ),
                  const _Close(),
                ],
              ),
            ),
            const SizedBox(height: 14),
            _Find(_words, _first),
            const SizedBox(height: 22),
            ...?_found(context),
            if (_words.text.trim().isEmpty) ...widget.cards(context),
          ],
        ),
      ),
    );
  }
}

class _Close extends StatelessWidget {
  const _Close();

  @override
  Widget build(BuildContext context) => Semantics(
    container: true,
    child: GlassSurface(
      child: circle(
        context.words.commonClose,
        Icons.close_rounded,
        () => SettingsWays.out(context),
        flat: true,
      ),
    ),
  );
}

class _Leave extends StatelessWidget {
  const _Leave();

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final words = context.words.wideSettingsLeave;
    return Press(
      words,
      () => SettingsWays.out(context),
      ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 44),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 8),
          child: Row(
            spacing: 9,
            children: [
              WpGlyph(Icons.arrow_back_ios_new, size: 18, color: ink),
              Expanded(
                child: text(
                  words,
                  PhoneText.body.size,
                  weight: FontWeight.w600,
                  tracking: -.3,
                ),
              ),
            ],
          ),
        ),
      ),
      radius: 14,
      grow: false,
    );
  }
}

class _Find extends StatelessWidget {
  const _Find(this.words, this.first);
  final TextEditingController words;
  final VoidCallback first;

  KeyEventResult _key(FocusNode node, KeyEvent event) {
    if (event is! KeyDownEvent) return KeyEventResult.ignored;
    if (event.logicalKey == LogicalKeyboardKey.escape &&
        words.text.isNotEmpty) {
      words.clear();
      return KeyEventResult.handled;
    }
    if (event.logicalKey == LogicalKeyboardKey.arrowDown) {
      node.focusInDirection(TraversalDirection.down);
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final focus = SettingsFind.of(context);
    final (hint, whole) = WholeLabel.of(
      context,
      context.words.wideSettingsFind,
      type(PhoneText.body.size, color: hintInk(context), tracking: -.2),
    );
    return DecoratedBox(
      decoration: BoxDecoration(
        color: tone.ink.withValues(alpha: .083),
        borderRadius: BorderRadius.circular(13),
      ),
      child: Row(
        children: [
          SizedBox(
            width: 38,
            child: Center(
              child: WpGlyph(Icons.search, size: 18, color: hintInk(context)),
            ),
          ),
          Expanded(
            child: Focus(
              canRequestFocus: false,
              skipTraversal: true,
              onKeyEvent: _key,
              child: TextField(
                controller: words,
                onSubmitted: (_) => first(),
                onEditingComplete: () {},
                focusNode: focus,
                autocorrect: false,
                textInputAction: TextInputAction.search,
                style: type(
                  PhoneText.body.size,
                  color: tone.ink,
                  tracking: -.2,
                ),
                decoration: InputDecoration(
                  isDense: true,
                  filled: false,
                  border: InputBorder.none,
                  contentPadding: const EdgeInsets.symmetric(vertical: 9),
                  hintText: hint,
                  hint: whole,
                  hintMaxLines: 1,
                  hintStyle: type(
                    PhoneText.body.size,
                    color: hintInk(context),
                    tracking: -.2,
                  ),
                ),
              ),
            ),
          ),
          ListenableBuilder(
            listenable: words,
            builder: (context, _) => words.text.isEmpty
                ? const SizedBox(width: 12)
                : circle(
                    context.words.librarySearchClear,
                    Icons.cancel,
                    words.clear,
                    flat: true,
                    size: 38,
                    tint: hintInk(context),
                  ),
          ),
        ],
      ),
    );
  }
}

class SettingsMenuRow extends StatelessWidget {
  const SettingsMenuRow(
    this.title,
    this.open, {
    required this.leading,
    this.subtitle,
    this.trailing,
    this.chosen = false,
    super.key,
  });
  final String title;
  final String? subtitle;
  final VoidCallback open;
  final Widget leading;
  final Widget? trailing;
  final bool chosen;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    const corners = BorderRadius.all(Radius.circular(14));
    return Semantics(
      container: true,
      button: true,
      selected: chosen,
      child: RowRing(
        radius: 14,
        (focused) => InkWell(
          onTap: open,
          onFocusChange: focused,
          borderRadius: corners,
          splashFactory: NoSplash.splashFactory,
          hoverColor: tone.ink.withValues(alpha: .06),
          focusColor: Colors.transparent,
          highlightColor: tone.ink.withValues(alpha: .1),
          child: Container(
            constraints: const BoxConstraints(minHeight: 44),
            padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
            decoration: BoxDecoration(
              color: chosen ? tone.ink.withValues(alpha: .12) : null,
              borderRadius: corners,
            ),
            child: Row(
              children: [
                leading,
                const SizedBox(width: 12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text(
                        title,
                        PhoneText.body.size,
                        tracking: chosen ? -.6 : -.3,
                        weight: chosen ? FontWeight.w600 : null,
                      ),
                      if (subtitle case final more?)
                        text(
                          more,
                          PhoneText.note.size,
                          tracking: -.1,
                          color: muted,
                        ),
                    ],
                  ),
                ),
                if (trailing case final last?) ...[
                  const SizedBox(width: 8),
                  last,
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}
