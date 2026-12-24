List<String> searchLeads(
  Iterable<String?> authors, {
  Iterable<String> recent = const [],
  int most = 4,
}) {
  final seen = {for (final term in recent) term.trim().toLowerCase()};
  final leads = <String>[];
  for (final author in authors) {
    final name = author?.trim() ?? '';
    if (name.isEmpty || !seen.add(name.toLowerCase())) continue;
    leads.add(name);
    if (leads.length == most) break;
  }
  return leads;
}
