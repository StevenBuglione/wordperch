import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import 'phone_choice.dart';
import 'phone_rows.dart';

class OptionGroup extends StatelessWidget {
  const OptionGroup(this.children, {this.title, this.note, super.key});
  final String? title, note;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    if (displayOf(context).mobile) {
      return PhoneGroup(children, title: title, footer: note);
    }
    final tones = Tones.of(context);
    final tv = displayOf(context).couch;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (title != null) ...[
          Semantics(
            header: true,
            container: true,
            child: text(title!, tv ? 23 : 13, color: muted),
          ),
          gap(7),
        ],
        Material(
          borderRadius: BorderRadius.circular(tv ? 20 : 15),
          color: tones.raised,
          clipBehavior: Clip.antiAlias,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final (i, child) in children.indexed) ...[
                if (i > 0) Divider(color: tones.control, height: 1, indent: 16),
                child,
              ],
            ],
          ),
        ),
        if (note != null) ...[gap(7), text(note!, tv ? 21 : 13, color: muted)],
        gap(tv ? 32 : 20),
      ],
    );
  }
}

class Option extends StatelessWidget {
  const Option(
    this.label, {
    this.hint,
    this.child,
    this.trailing,
    this.onTap,
    super.key,
  });
  final String label;
  final String? hint;
  final Widget? child, trailing;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    if (displayOf(context).mobile) {
      if (child case final InlineChoice choice) {
        return choice.phone(label, hint);
      }
      return PhoneRow(label, subtitle: hint, onTap: onTap, trailing: trailing);
    }
    return Semantics(
      container: true,
      child: InkWell(
        onTap: onTap,
        child: Padding(
          padding: EdgeInsets.symmetric(
            horizontal: tv ? 22 : 16,
            vertical: tv ? 18 : 13,
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Expanded(
                    child: text(
                      label,
                      tv ? 26 : 16,
                      bold: true,
                      phone: PhoneText.body,
                    ),
                  ),
                  if (trailing != null)
                    Flexible(
                      child: Align(
                        alignment: AlignmentDirectional.centerEnd,
                        child: trailing!,
                      ),
                    ),
                  if (onTap != null)
                    const WpGlyph(Icons.chevron_right, size: 19),
                ],
              ),
              if (hint != null) ...[
                gap(4),
                text(hint!, tv ? 20 : 13, color: muted),
              ],
              if (child != null) ...[gap(9), child!],
            ],
          ),
        ),
      ),
    );
  }
}

abstract interface class InlineChoice {
  Widget phone(String label, String? help);
}

class Options<T> extends StatelessWidget implements InlineChoice {
  @override
  Widget phone(String label, String? help) =>
      PhoneChoice(label, values, current, choose, help: help);

  const Options(this.values, this.current, this.choose, {super.key});
  final Map<T, String> values;
  final T current;
  final ValueChanged<T> choose;
  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final tv = displayOf(context).couch;
    return Container(
      padding: const EdgeInsets.all(3),
      decoration: pane(
        fill: tones.ink.withValues(alpha: .06),
        radius: tv ? 28 : 22,
      ),
      child: Wrap(
        children: [
          for (final entry in values.entries)
            Semantics(
              selected: entry.key == current,
              child: TextButton(
                style: TextButton.styleFrom(
                  backgroundColor: entry.key == current
                      ? tones.ink.withValues(alpha: .17)
                      : Colors.transparent,
                  foregroundColor: tones.ink,
                  minimumSize: Size(tv ? 100 : 64, tv ? 50 : 44),
                  visualDensity: VisualDensity.standard,
                  padding: EdgeInsets.symmetric(horizontal: tv ? 22 : 14),
                  shape: const StadiumBorder(),
                ),
                onPressed: () => choose(entry.key),
                child: text(
                  entry.value,
                  tv ? 23 : 14,
                  bold: entry.key == current,
                  color: entry.key == current ? white : muted,
                  phone: PhoneText.second,
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class OptionPicker<T> extends StatelessWidget {
  const OptionPicker(
    this.label,
    this.values,
    this.current,
    this.choose, {
    this.hint,
    super.key,
  });
  final String label;
  final String? hint;
  final Map<T, String> values;
  final T current;
  final ValueChanged<T> choose;
  @override
  Widget build(BuildContext context) => displayOf(context).mobile
      ? PhoneChoice(label, values, current, choose, help: hint)
      : Option(
          label,
          hint: hint,
          trailing: text(
            values[current] ?? '',
            displayOf(context).couch ? 23 : 15,
            color: muted,
          ),
          onTap: () async {
            final next = await showPanel<T>(
              context,
              Builder(
                builder: (c) => Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Semantics(
                      container: true,
                      header: true,
                      child: text(
                        label,
                        displayOf(c).mobile ? 17 : 22,
                        bold: true,
                      ),
                    ),
                    for (final entry in values.entries)
                      ListTile(
                        selected: entry.key == current,
                        autofocus: entry.key == current,
                        title: Text(entry.value),
                        trailing: entry.key == current
                            ? const WpGlyph(Icons.check)
                            : null,
                        onTap: () => Navigator.pop(c, entry.key),
                      ),
                  ],
                ),
              ),
            );
            if (context.mounted && next != null && next != current) {
              choose(next);
            }
          },
        );
}
