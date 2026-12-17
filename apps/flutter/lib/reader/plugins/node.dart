import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'package:flutter/material.dart';
import 'package:url_launcher/url_launcher.dart';
import '../../data/api.dart';
import '../../data/discovery.dart' show items;
import '../../kit.dart';
import '../components.dart';

typedef PluginAction = void Function(Json node, {bool? on, String? value});

/// Only render the closed catalog exposed by the server. Unknown parts are
/// absent, including when a newer plugin returns them alongside known ones.
class ViewPart extends StatelessWidget {
  const ViewPart(
    this.part,
    this.change, {
    this.depth = 0,
    this.pending,
    this.optimistic,
    super.key,
  });
  final Json part;
  final PluginAction? change;
  final int depth;
  final Json? pending, optimistic;
  @override
  Widget build(BuildContext context) {
    if (depth > 3) return const SizedBox.shrink();
    final tv = displayOf(context).couch;
    final node = identical(pending, part) ? optimistic ?? part : part;
    final label = node['label'] as String? ?? '';
    final spoken = node['accessibilityLabel'] as String? ?? label;
    final active = change;
    final small = tv ? 21.0 : 15.0;
    switch (node['type']) {
      case 'section':
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          mainAxisSize: MainAxisSize.min,
          spacing: 10,
          children: [
            if (depth > 0)
              Semantics(
                header: true,
                child: text(node['title'] as String, small + 2, bold: true),
              ),
            for (final child in items(node, 'children').take(50))
              ViewPart(
                child,
                change,
                depth: depth + 1,
                pending: pending,
                optimistic: optimistic,
              ),
            if (depth == 0 && node['footnote'] != null)
              text(node['footnote'] as String, small - 2, color: muted),
          ],
        );
      case 'text':
        final words = node['text'] as String;
        return switch (node['style']) {
          'FOOTNOTE' => text(words, small - 2, color: muted),
          'SECONDARY' => text(words, small, color: muted),
          _ => text(words, small + 2, book: true),
        };
      case 'row':
        return MergeSemantics(
          child: Row(
            spacing: 12,
            children: [
              Expanded(child: text(label, small, color: muted)),
              Flexible(child: text(node['value'] as String, small, bold: true)),
            ],
          ),
        );
      case 'chips':
        return Wrap(
          spacing: 8,
          runSpacing: 6,
          children: [
            for (final item in (node['labels'] as List).cast<String>().take(20))
              Chip(label: Text(item), visualDensity: VisualDensity.compact),
          ],
        );
      case 'link':
        final raw = node['url'] as String;
        final target = Uri.tryParse(raw);
        if (tv ||
            target == null ||
            !target.isScheme('https') ||
            target.host.isEmpty ||
            target.userInfo.isNotEmpty ||
            raw.length > 2000) {
          return const SizedBox.shrink();
        }
        return Align(
          alignment: Alignment.centerLeft,
          child: OutlinedButton.icon(
            icon: const WpGlyph(Icons.open_in_new),
            label: Text(label, semanticsLabel: 'Open $label in browser'),
            onPressed: () async {
              try {
                if (await launchUrl(
                  target,
                  mode: LaunchMode.externalApplication,
                )) {
                  return;
                }
              } catch (_) {
                /* report an unavailable browser below */
              }
              if (context.mounted) {
                toast(context, context.words.clientCouldnTOpenTheLink);
              }
            },
          ),
        );
      case 'progress':
        final percent = (node['value'] as num).toDouble().clamp(0.0, 1.0);
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            ExcludeSemantics(child: text(label, small)),
            gap(7),
            LinearProgressIndicator(
              value: percent,
              semanticsLabel: label,
              semanticsValue: '${(percent * 100).toInt()}%',
            ),
          ],
        );
      case 'action':
      case 'button':
        final caption = Text(label, semanticsLabel: spoken);
        final run = active == null ? null : () => active(part);
        return Align(
          alignment: Alignment.centerLeft,
          child: node['style'] == 'PRIMARY'
              ? FilledButton(onPressed: run, child: caption)
              : OutlinedButton(onPressed: run, child: caption),
        );
      case 'toggle':
        return SwitchListTile.adaptive(
          contentPadding: EdgeInsets.zero,
          title: Text(label, semanticsLabel: spoken),
          subtitle: node['description'] == null
              ? null
              : Text(node['description'] as String),
          value: node['on'] == true,
          onChanged: active == null ? null : (on) => active(part, on: on),
        );
      case 'choice':
        final choices = items(node, 'options');
        if (choices.isEmpty) return const SizedBox.shrink();
        final selected = node['selected'] as String;
        void select(String value) {
          if (value != selected) active?.call(part, value: value);
        }
        final compact =
            choices.length <= 3 &&
            choices.map((j) => j['label']).join().length <= 30;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 8,
          children: [
            Text(label, semanticsLabel: spoken),
            if (compact)
              SegmentedButton<String>(
                showSelectedIcon: false,
                segments: [
                  for (final option in choices)
                    ButtonSegment(
                      value: option['value'] as String,
                      label: Text(option['label'] as String),
                    ),
                ],
                selected: {selected},
                onSelectionChanged: active == null
                    ? null
                    : (v) => select(v.single),
              )
            else
              Wrap(
                spacing: 8,
                runSpacing: 6,
                children: [
                  for (final option in choices)
                    ChoiceChip(
                      label: Text(option['label'] as String),
                      selected: option['value'] == selected,
                      onSelected: active == null
                          ? null
                          : (_) => select(option['value'] as String),
                    ),
                ],
              ),
          ],
        );
      default:
        return const SizedBox.shrink();
    }
  }
}
