{ pkgs, ... }:
{
  languages.javascript.enable = true;
  languages.javascript.package = pkgs.nodejs_24;
  languages.python.enable = true;
}
