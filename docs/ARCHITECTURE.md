# Architecture

```
Sources (relevés déposés, navigateur intégré, courriels IMAP)
   │  lecture par règles fixes, sans IA (ingest, recipe)
   ▼
Coffre chiffré (vault) ──► Tableau de bord (interface)
   │
   ▼  séparation : brut au coffre, version caviardée exposée (redact, ingest::split)
Outils du cerveau (agent) ──► Ollama local │ Ollama Cloud │ Claude API │ Claude Desktop (MCP)
```

## Le cerveau

Les outils sont décrits en JSON Schema (`agent::tool_schemas`), format accepté par l'API d'Ollama, l'API Claude et MCP.

- Lecture : `list_transactions`, `spending_by_category`, `list_recurring`, `list_categories`. Toujours anonymisé.
- Écriture : `set_category`, `create_rule`. Journalisées dans `action_log` avec de quoi annuler (`Agent::undo_last`).

Claude avec abonnement : Anthropic n'autorise pas une app tierce à utiliser la connexion claude.ai. L'app expose donc un serveur MCP local auquel Claude Desktop, connecté à l'abonnement de l'utilisateur, se branche.

## Catégorisation

1. Règles de l'utilisateur. 2. Règles intégrées (marchands canadiens courants). 3. Pour le reste, suggestion du cerveau à partir du marchand caviardé. Chaque validation devient une règle.

## Relevés automatisés

L'utilisateur se connecte dans un Chromium séparé. Une recette JSON (`recipes/`) mène ensuite aux relevés de la période et les télécharge. Une recette est validée avant exécution (`Recipe::validate`) et chaque clic est revérifié sur la page. Si le site change, le cerveau peut proposer une nouvelle recette à partir de la structure de la page (sans montants), que l'utilisateur valide.
