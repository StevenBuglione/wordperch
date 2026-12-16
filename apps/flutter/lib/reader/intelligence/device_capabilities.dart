import 'package:flutter/material.dart';
import '../../data/personal.dart';
import '../../kit.dart';

/// These are upper bounds for the connection. They never authorize a task.
class DeviceCapabilities extends StatefulWidget {
  const DeviceCapabilities(this.provider, {required this.passages, super.key});
  final PersonalProvider provider;
  final bool passages;

  @override
  State<DeviceCapabilities> createState() => _DeviceCapabilitiesState();
}

class _DeviceCapabilitiesState extends State<DeviceCapabilities> {
  bool expanded = false;
  @override
  Widget build(BuildContext context) {
    final chat = widget.provider == PersonalProvider.chatgpt;
    final highlight = chat && widget.passages;
    final rows = {
      'Text': highlight ? 'Explain highlights' : 'Input and output',
      'Images': highlight
          ? 'Unavailable'
          : chat
          ? 'Input only'
          : 'Input and output',
      'Voice': highlight
          ? 'Unavailable'
          : chat
          ? 'Unsupported'
          : 'Recorded audio',
    };
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          gap(20),
          Row(
            children: [
              const Icon(Icons.lock_outline, size: 18),
              gap(10),
              Expanded(
                child: Semantics(
                  header: true,
                  child: text('Reading access', 16, bold: true),
                ),
              ),
              Flexible(
                child: text(
                  highlight ? 'Ask every time' : 'Off',
                  15,
                  color: muted,
                ),
              ),
            ],
          ),
          gap(10),
          text(
            highlight
                ? 'Only a highlight you approve goes to OpenAI. Private books, your notes and nearby text stay here.'
                : 'Books, notes and questions stay on your server. This connection can’t use voice or perform actions.',
            14,
            color: muted,
            height: 1.4,
          ),
          Semantics(
            container: true,
            button: true,
            expanded: expanded,
            child: ListTile(
              contentPadding: EdgeInsets.zero,
              title: const Text('Model capabilities'),
              trailing: Icon(expanded ? Icons.expand_less : Icons.expand_more),
              onTap: () => setState(() => expanded = !expanded),
            ),
          ),
          AnimatedSize(
            duration: motion(context, 180),
            curve: curve,
            alignment: Alignment.topCenter,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (expanded) ...[
                  for (final row in rows.entries)
                    Semantics(
                      container: true,
                      child: MergeSemantics(
                        child: Padding(
                          padding: const EdgeInsets.symmetric(vertical: 6),
                          child: Row(
                            children: [
                              Expanded(flex: 5, child: text(row.key, 15)),
                              Expanded(
                                flex: 7,
                                child: text(row.value, 14, color: muted),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  gap(10),
                  text(
                    highlight
                        ? 'Requires a model that supports text input and output. No automatic requests or fallback.'
                        : chat
                        ? 'Eligible models can read images and reply in text. Live voice and image generation are unavailable through this sign-in.'
                        : 'Text, images and recorded audio depend on the model and route. Live conversation requires separate support.',
                    14,
                    color: muted,
                    height: 1.38,
                  ),
                  gap(12),
                ],
              ],
            ),
          ),
        ],
      ),
    );
  }
}
