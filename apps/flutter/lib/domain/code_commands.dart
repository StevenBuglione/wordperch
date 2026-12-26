enum CodePlace { told, program, docker, folder }

List<(CodePlace, String)> codeCommands(String? told, {bool recover = true}) {
  if (told != null && told.isNotEmpty) return [(CodePlace.told, told)];
  final words = 'admin ${recover ? 'recover' : 'claim'}';
  return [
    (CodePlace.program, 'wordperch $words'),
    (CodePlace.docker, 'docker compose exec wordperch wordperch $words'),
    (CodePlace.folder, './start $words'),
  ];
}
