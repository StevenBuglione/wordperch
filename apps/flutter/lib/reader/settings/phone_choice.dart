import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/menu_look.dart';
import '../../ui/menu_note.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'heading.dart';
import 'phone_rows.dart';
import 'route.dart';

typedef ChoiceWords<T> = ({String title, Map<T, String> values, String? help});

class PhoneChoice<T> extends StatefulWidget {
  const PhoneChoice(
    this.label,
    this.values,
    this.current,
    this.change, {
    this.help,
    this.preview = false,
    this.inset = true,
    this.fallback,
    super.key,
  });
  final String label;
  final bool preview, inset;
  final Map<T, String> values;
  final T? current;
  final ValueChanged<T> change;
  final String? help, fallback;
  bool get local => !preview && values.isNotEmpty && values.length <= 8;
  ChoiceWords<T> get said => (title: label, values: values, help: help);

  @override
  State<PhoneChoice<T>> createState() => _PhoneChoiceState<T>();
}

class _PhoneChoiceState<T> extends State<PhoneChoice<T>> {
  late final _said = ValueNotifier(widget.said);

  @override
  void didUpdateWidget(PhoneChoice<T> old) {
    super.didUpdateWidget(old);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _said.value = widget.said;
    });
  }

  @override
  void dispose() {
    _said.dispose();
    super.dispose();
  }

  Future<void> _choose() async {
    final next = await pickPreference(
      context,
      (_) => _said.value,
      widget.current,
      changes: _said,
      local: widget.local,
    );
    if (mounted && next != null && next != widget.current) widget.change(next);
  }

  @override
  Widget build(BuildContext context) => PhoneRow(
    widget.label,
    value: widget.values[widget.current] ?? widget.fallback,
    disclosure: !widget.local,
    menu: widget.local,
    inset: widget.inset,
    trailing: widget.local
        ? WpGlyph(
            Icons.unfold_more,
            size: MenuLook.picks,
            color: Tones.of(context).secondary,
          )
        : null,
    onTap: _choose,
  );
}

Future<T?> pickPreference<T>(
  BuildContext context,
  ChoiceWords<T> Function(ReaderStrings words) said,
  T? current, {
  Listenable changes = const _Unchanging(),
  bool local = false,
}) {
  if (local) {
    return showGlassPopover<T>(
      context,
      width: MenuLook.widthOf(context),
      origin: AlignmentDirectional.topEnd,
      dismiss: context.words.commonClose,
      builder: (_) => ListenableBuilder(
        listenable: changes,
        builder: (c, _) {
          final (:title, :values, :help) = said(c.words);
          return Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              GlassMenuChoices<T>([
                for (final choice in values.entries)
                  GlassMenuItem(
                    choice.key,
                    choice.value,
                    null,
                    checked: current == choice.key,
                  ),
              ], heading: title),
              if (help != null) MenuNote(help),
            ],
          );
        },
      ),
    );
  }
  Widget buildPage(BuildContext _) => ListenableBuilder(
    listenable: changes,
    builder: (c, _) {
      final (:title, :values, :help) = said(c.words);
      return PhoneSettingsPage(title, [
        PhoneGroup([
          for (final entry in values.entries)
            PhoneRow(
              entry.value,
              disclosure: false,
              selected: entry.key == current,
              trailing: PhoneCheck(entry.key == current),
              onTap: () => Navigator.of(c).pop(entry.key),
            ),
        ], footer: help),
      ]);
    },
  );
  final reduced = motion(context, 320) == Duration.zero;
  final parent = ModalRoute.of(context);
  return Navigator.of(context).push<T>(
    SettingsDetail<T>(
      builder: buildPage,
      title: said(context.words).title,
      reduced: reduced,
      sheet: parent is SettingsDetail && parent.sheet,
    ),
  );
}

class _Unchanging extends Listenable {
  const _Unchanging();
  @override
  void addListener(VoidCallback listener) {}
  @override
  void removeListener(VoidCallback listener) {}
}
