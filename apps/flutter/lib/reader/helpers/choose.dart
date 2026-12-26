import 'package:cupertino_ui/cupertino_ui.dart'
    show
        CupertinoDatePicker,
        CupertinoDatePickerMode,
        CupertinoTextThemeData,
        CupertinoTheme,
        CupertinoThemeData;
import 'package:material_ui/material_ui.dart';

import '../../data/helpers.dart';
import '../../domain/helper_words.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../front/parts.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../settings/form_sheet.dart';
import 'parts.dart';

const _speaksForItself = 6;

Future<String?> chooseWord(
  BuildContext word,
  LibrarySession session,
  HelperTurn turn,
) => switch (turn.kind) {
  HelperTurnKind.one => showGlassMenu<String>(
    word,
    dismiss: word.words.commonClose,
    origin: AlignmentDirectional.topStart,
    beside: true,
    heading: turn.options.length > _speaksForItself ? null : turn.title,
    items: [
      for (final option in turn.options)
        GlassMenuItem(
          option.value,
          option.words,
          null,
          checked: option.value == turn.now,
        ),
    ],
  ),
  HelperTurnKind.clock => _time(word, turn),
  HelperTurnKind.collection => showPanel<String>(
    word,
    CollectionChoice(session, turn),
  ),
};

Future<String?> _time(BuildContext context, HelperTurn turn) async {
  final (hour, minute) = clockOf(turn.now);
  var draft = DateTime(2000, 1, 1, hour, minute);
  final saved = await showPhoneForm(
    context,
    Builder(
      builder: (context) => PhoneForm(
        turn.title,
        [
          SizedBox(
            height: 210,
            child: CupertinoTheme(
              data: CupertinoThemeData(
                brightness: Tones.of(context) == Tones.paper
                    ? Brightness.light
                    : Brightness.dark,
                textTheme: CupertinoTextThemeData(
                  dateTimePickerTextStyle: TextStyle(
                    fontFamily: interfaceFamily(21),
                    fontSize: 21,
                    color: Tones.of(context).ink,
                  ),
                ),
              ),
              child: CupertinoDatePicker(
                mode: CupertinoDatePickerMode.time,
                initialDateTime: draft,
                use24hFormat: MediaQuery.alwaysUse24HourFormatOf(context),
                onDateTimeChanged: (time) => draft = time,
              ),
            ),
          ),
        ],
        busy: false,
        submit: context.words.commonSave,
        onSave: () => Navigator.pop(context, true),
      ),
    ),
  );
  return saved ?? false ? clockValue(draft) : null;
}

class CollectionChoice extends StatelessWidget {
  const CollectionChoice(this.session, this.turn, {super.key});
  final LibrarySession session;
  final HelperTurn turn;

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    padding: const EdgeInsets.fromLTRB(UiEdge.page, 8, UiEdge.page, 24),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: text(
            turn.title,
            PhoneText.heading.size,
            weight: FontWeight.w700,
            tracking: -.5,
          ),
        ),
        gap(18),
        if (turn.optional ?? false)
          CollectionRow(
            session,
            HelperOption(value: '', words: context.words.helpersAllBooks),
            (value) => Navigator.pop(context, value),
            chosen: turn.now.isEmpty,
          ),
        CollectionRows(session, turn, (value) => Navigator.pop(context, value)),
      ],
    ),
  );
}

class CollectionRows extends StatelessWidget {
  const CollectionRows(this.session, this.turn, this.choose, {super.key});
  final LibrarySession session;
  final HelperTurn turn;
  final ValueChanged<String> choose;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      for (final option in turn.options)
        CollectionRow(
          session,
          option,
          choose,
          chosen: option.value == turn.now,
        ),
      if (turn.options.isEmpty)
        text(
          context.words.helpersNoCollections,
          PhoneText.body.size,
          color: quiet(context),
          height: 1.35,
        ),
    ],
  );
}

class CollectionRow extends StatelessWidget {
  const CollectionRow(
    this.session,
    this.option,
    this.choose, {
    this.chosen = false,
    super.key,
  });
  final LibrarySession session;
  final HelperOption option;
  final ValueChanged<String> choose;
  final bool chosen;

  @override
  Widget build(BuildContext context) {
    final count = switch (option.count) {
      final count? => bookCount(context, count),
      null => null,
    };
    final covers = [
      for (final book in option.books ?? const <HelperBook>[]) coverOf(book),
    ];
    return Semantics(
      selected: chosen,
      child: Press(
        [option.words, ?count].join(', '),
        () => choose(option.value),
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 82),
          child: Row(
            spacing: 16,
            children: [
              SizedBox(
                width: 72,
                child: Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: covers.isEmpty
                      ? WpGlyph(
                          Icons.library_books_outlined,
                          size: 30,
                          color: quiet(context),
                        )
                      : CoverPile(session, covers, 66),
                ),
              ),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(
                      option.words,
                      PhoneText.body.size,
                      weight: FontWeight.w600,
                      tracking: -.35,
                    ),
                    if (count != null)
                      text(count, PhoneText.second.size, color: quiet(context)),
                  ],
                ),
              ),
              if (chosen)
                WpGlyph(Icons.check, size: 21, color: Tones.of(context).accent),
            ],
          ),
        ),
        radius: UiCorner.small,
        grow: false,
      ),
    );
  }
}
