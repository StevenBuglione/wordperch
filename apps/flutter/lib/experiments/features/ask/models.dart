import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/tool_page.dart';
import '../accounts/profile.dart';
import 'conversations.dart';

class AssistantPicker extends StatefulWidget {
  const AssistantPicker(this.d, {this.all = false, super.key});
  final Display d;
  final bool all;
  @override
  State<AssistantPicker> createState() => _AssistantPicker();
}

class _AssistantPicker extends State<AssistantPicker> {
  String query = '';
  late bool all = widget.all;
  @override
  Widget build(BuildContext context) {
    final p = context.watch<Profile>();
    final data = p.library;
    final shown = assistantModels.indexed.where(
      (entry) => all
          ? entry.$2.toString().toLowerCase().contains(query)
          : entry.$1 < 3,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (all)
          TextField(
            onChanged: (v) => setState(() => query = v.toLowerCase().trim()),
            decoration: const InputDecoration(
              prefixIcon: WpGlyph(Icons.search),
              hintText: 'Find a model or provider',
              filled: true,
            ),
          ),
        if (shown.isEmpty)
          Padding(
            padding: const EdgeInsets.all(14),
            child: text('No matching models', 16, color: muted),
          ),
        for (final (i, m) in shown)
          ToolRow(
            widget.d,
            m.$1,
            () {
              data.model = m.$1;
              p.choose('manual', i + 1);
              Navigator.pop(context);
            },
            subtitle: m.$2,
            checked: m.$1 == data.model,
            icon: i == 2 || i == 4 ? Icons.blur_circular : Icons.ac_unit,
          ),
        if (!all && ![3, 4].contains(p.pick('manual'))) ...[
          ToolRow(
            widget.d,
            'Thinking',
            () => p.toggle('Disable thinking'),
            checked: !p.on('Disable thinking'),
          ),
          if (!p.on('Disable thinking'))
            OptionDial(
              widget.d,
              'Effort',
              const ['Medium', 'High', 'Low'],
              p.pick('effort'),
              (v) => p.choose('effort', v),
            ),
        ],
        if (!all)
          ToolRow(
            widget.d,
            'All models',
            () => setState(() => all = true),
            icon: Icons.expand_more,
          ),
        gap(12),
        text('Sample models · No requests sent', 14, color: muted),
      ],
    );
  }
}
