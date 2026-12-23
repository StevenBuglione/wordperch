import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import 'phone_rows.dart';

class PhoneDisclosure extends StatefulWidget {
  const PhoneDisclosure(
    this.label,
    this.rows, {
    this.value,
    this.leading,
    this.footer,
    this.indent = 20,
    super.key,
  });
  final String label;
  final List<Widget> rows;
  final String? value, footer;
  final Widget? leading;
  final double indent;

  @override
  State<PhoneDisclosure> createState() => _PhoneDisclosureState();
}

class _PhoneDisclosureState extends State<PhoneDisclosure> {
  bool _open = false;

  @override
  Widget build(BuildContext context) => AnimatedSize(
    duration: motion(context, 220),
    curve: Curves.easeOutCubic,
    alignment: Alignment.topCenter,
    child: PhoneGroup(
      [
        Semantics(
          expanded: _open,
          child: PhoneRow(
            widget.label,
            value: widget.value,
            leading: widget.leading,
            disclosure: false,
            trailing: WpGlyph(
              _open ? Icons.expand_less : Icons.expand_more,
              size: 20,
              color: Tones.of(context).secondary,
            ),
            onTap: () => setState(() => _open = !_open),
          ),
        ),
        if (_open) ...widget.rows,
      ],
      indent: widget.indent,
      footer: _open ? widget.footer : null,
    ),
  );
}
