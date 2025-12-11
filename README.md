# Proxmox Manager

Outil de gestion Proxmox VE avec interface en ligne de commande (CLI) et interface graphique (GUI) pour gérer vos machines virtuelles, le clonage, cloud-init, VLANs et IPs de failover.

## 🚀 Fonctionnalités

- **Gestion des VMs** : Liste, création, clonage, démarrage, arrêt, redémarrage, suppression
- **Templates** : Conversion de VMs en templates
- **Cloud-init** : Configuration complète (utilisateur, clés SSH, DNS, IP statique/DHCP)
- **Réseau** : Gestion des interfaces réseau, bridges, VLANs
- **IPs de failover** : Attribution et gestion des IPs de failover
- **Stockage** : Visualisation des stockages disponibles
- **Cluster** : Support multi-nœuds Proxmox
- **Authentification** : Support token API ou mot de passe

## 📋 Prérequis

- **Rust** : Version 1.70 ou supérieure
- **Proxmox VE** : Serveur Proxmox accessible via API
- **Accès réseau** : Connexion au serveur Proxmox (port 8006 par défaut)

### Installation de Rust

Si Rust n'est pas installé :

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env
```

## 🔧 Installation

### Compilation depuis les sources

```bash
# Cloner le dépôt (si nécessaire)
cd rust-prox-ansible/proxmox-manager

# Compiler le projet
cargo build --release

# Les binaires seront disponibles dans :
# - target/release/pvm (CLI)
# - target/release/pvm-gui (GUI)
```

### Installation globale (optionnel)

```bash
# Installer les binaires dans le PATH système
cargo install --path .

# Ou installer depuis le répertoire de build
sudo cp target/release/pvm /usr/local/bin/
sudo cp target/release/pvm-gui /usr/local/bin/
```

## ⚙️ Configuration

Avant d'utiliser l'outil, vous devez initialiser la configuration :

```bash
pvm init
```

Le script interactif vous demandera :
- **Host Proxmox** : Adresse IP ou hostname (ex: `192.168.1.100:8006`)
- **Username** : Nom d'utilisateur (par défaut: `root`)
- **Realm** : Domaine d'authentification (par défaut: `pam`)
- **Authentification** : Token API ou mot de passe
- **SSL** : Vérification du certificat SSL
- **Valeurs par défaut** : Stockage, bridge réseau, VLAN (optionnel)

La configuration est sauvegardée dans `~/.config/proxmox-manager/config.toml` avec des permissions restrictives (600).

### Configuration manuelle

Vous pouvez également éditer directement le fichier de configuration :

```bash
nano ~/.config/proxmox-manager/config.toml
```

Exemple de configuration :

```toml
[server]
host = "192.168.1.100:8006"
username = "root"
realm = "pam"
token_id = "user@pam!tokenid"
token_secret = "your-token-secret"
verify_ssl = false
default_node = "pve"

[defaults]
storage = "local-lvm"
bridge = "vmbr0"
vlan = 100
memory = 2048
cores = 2
ci_user = "admin"
dns_servers = ["1.1.1.1", "8.8.8.8"]
gateway4 = "192.168.1.1"

[[failover_ips]]
ip = "203.0.113.10/32"
mac = "00:11:22:33:44:55"
comment = "Production failover IP"
```

## 📖 Utilisation

### Interface en ligne de commande (CLI)

#### Lister les VMs

```bash
# Liste toutes les VMs
pvm list

# Liste uniquement les templates
pvm list --templates

# Liste uniquement les VMs en cours d'exécution
pvm list --running

# Filtrer par nœud
pvm list --node pve

# Format JSON
pvm list --format json

# Format simple (IDs uniquement)
pvm list --format quiet
```

#### Afficher les détails d'une VM

```bash
pvm show 100
```

#### Cloner une VM

```bash
# Mode interactif
pvm clone

# Mode direct
pvm clone --source 100 --target-id 101 --name "vm-clone" --full

# Avec configuration cloud-init automatique
pvm clone --source 100 --target-id 101 --name "vm-clone" --cloud-init --wait
```

#### Gérer l'état des VMs

```bash
# Démarrer une VM
pvm start 100

# Démarrer plusieurs VMs
pvm start 100 101 102

# Arrêter une VM (graceful)
pvm stop 100

# Arrêter une VM (force)
pvm stop 100 --force

# Redémarrer une VM
pvm reboot 100

# Arrêt gracieux
pvm shutdown 100
```

#### Supprimer une VM

```bash
# Avec confirmation
pvm delete 100

# Supprimer sans confirmation
pvm delete 100 --yes

# Supprimer avec purge (supprime toutes les données)
pvm delete 100 --purge --yes
```

#### Créer une VM

```bash
# Mode interactif
pvm create --interactive

# Création simple
pvm create --name "nouvelle-vm"
```

#### Convertir en template

```bash
pvm template 100
```

#### Configuration Cloud-init

```bash
# Mode interactif
pvm cloud-init set --vmid 100 --interactive

# Configuration directe
pvm cloud-init set --vmid 100 \
  --user admin \
  --ssh-key ~/.ssh/id_rsa.pub \
  --ip 192.168.1.100/24 \
  --gateway 192.168.1.1 \
  --dns "1.1.1.1,8.8.8.8"

# Utiliser DHCP
pvm cloud-init set --vmid 100 --dhcp

# Afficher la configuration
pvm cloud-init show --vmid 100

# Régénérer le disque cloud-init
pvm cloud-init regenerate --vmid 100
```

#### Gestion réseau

```bash
# Lister les interfaces d'une VM
pvm network list --vmid 100

# Ajouter une interface réseau
pvm network add --vmid 100 --interface 1 --bridge vmbr0

# Ajouter avec VLAN
pvm network add --vmid 100 --interface 1 --bridge vmbr0 --vlan 100

# Mode interactif
pvm network add --vmid 100 --interactive

# Supprimer une interface
pvm network remove --vmid 100 --interface 1

# Lister les bridges disponibles
pvm network bridges --node pve
```

#### Gestion VLAN

```bash
# Définir un VLAN
pvm vlan set --vmid 100 --interface 0 --tag 100

# Supprimer un VLAN
pvm vlan remove --vmid 100 --interface 0

# Mode interactif
pvm vlan interactive --vmid 100
```

#### Gestion des IPs de failover

```bash
# Lister les IPs configurées
pvm failover list

# Assigner une IP de failover
pvm failover assign --ip 203.0.113.10 --vmid 100

# Mode interactif
pvm failover assign --interactive
```

#### Stockage

```bash
# Afficher les stockages disponibles
pvm storage

# Filtrer par nœud
pvm storage --node pve
```

#### Nœuds du cluster

```bash
# Afficher les nœuds du cluster
pvm nodes
```

### Interface graphique (GUI)

Lancer l'interface graphique :

```bash
pvm-gui
```

L'interface graphique offre :
- **Dashboard** : Vue d'ensemble du cluster
- **Liste des VMs** : Affichage et gestion des VMs
- **Création/Clonage** : Assistants interactifs
- **Configuration réseau** : Gestion visuelle des interfaces
- **Stockage** : Visualisation des espaces de stockage

## 🔐 Sécurité

- La configuration contient des identifiants sensibles. Le fichier est automatiquement protégé avec des permissions `600` (lecture/écriture pour le propriétaire uniquement).
- Il est recommandé d'utiliser des tokens API plutôt que des mots de passe.
- Pour la production, activez la vérification SSL (`verify_ssl = true`).

## 🛠️ Options globales

Toutes les commandes acceptent les options globales suivantes :

```bash
# Spécifier un host différent
pvm --host 192.168.1.200:8006 list

# Spécifier un utilisateur différent
pvm --user admin list

# Spécifier un nœud par défaut
pvm --node pve2 list

# Format de sortie
pvm --format json list
pvm --format quiet list

# Mode verbeux
pvm --verbose list
```

## 📝 Exemples d'utilisation

### Scénario 1 : Cloner une VM avec cloud-init

```bash
# 1. Lister les templates disponibles
pvm list --templates

# 2. Cloner un template avec cloud-init
pvm clone --source 9000 --target-id 101 --name "web-server" --cloud-init --wait

# 3. Configurer cloud-init si nécessaire
pvm cloud-init set --vmid 101 --interactive

# 4. Démarrer la VM
pvm start 101
```

### Scénario 2 : Créer une VM avec VLAN

```bash
# 1. Créer la VM
pvm create --name "vm-vlan" --interactive

# 2. Ajouter une interface avec VLAN
pvm network add --vmid 102 --interface 0 --bridge vmbr0 --vlan 100

# 3. Configurer cloud-init avec IP statique
pvm cloud-init set --vmid 102 \
  --user admin \
  --ip 192.168.100.10/24 \
  --gateway 192.168.100.1
```

### Scénario 3 : Gestion de plusieurs VMs

```bash
# Démarrer plusieurs VMs
pvm start 100 101 102

# Arrêter toutes les VMs d'un nœud
pvm list --node pve --format quiet | xargs pvm stop

# Redémarrer toutes les VMs en cours d'exécution
pvm list --running --format quiet | xargs pvm reboot
```

## 🐛 Dépannage

### Erreur de connexion

```bash
# Vérifier la connectivité
ping <host-proxmox>

# Vérifier le port
telnet <host-proxmox> 8006
```

### Erreur d'authentification

- Vérifiez vos identifiants dans la configuration
- Pour les tokens API, vérifiez le format : `user@realm!tokenid`
- Réinitialisez la configuration : `pvm init`

### Erreur SSL

Si vous obtenez des erreurs SSL, vous pouvez temporairement désactiver la vérification dans la configuration (`verify_ssl = false`). Pour la production, configurez correctement les certificats.

### Logs de débogage

Activez les logs détaillés :

```bash
RUST_LOG=debug pvm list
```

## 📚 Structure du projet

```
proxmox-manager/
├── src/
│   ├── main.rs          # Point d'entrée CLI
│   ├── lib.rs           # Bibliothèque principale
│   ├── api/             # Client API Proxmox
│   ├── cli/             # Commandes CLI
│   ├── config/          # Gestion de la configuration
│   ├── models/          # Modèles de données
│   └── gui/             # Interface graphique
│       ├── main.rs      # Point d'entrée GUI
│       ├── app.rs       # Application principale
│       ├── views/       # Vues de l'interface
│       └── widgets/     # Composants UI
└── Cargo.toml           # Dépendances Rust
```

## 🤝 Contribution

Les contributions sont les bienvenues ! N'hésitez pas à ouvrir une issue ou une pull request.

## 📄 Licence

MIT License - Voir le fichier LICENSE pour plus de détails.

## 🔗 Liens utiles

- [Documentation Proxmox VE API](https://pve.proxmox.com/pve-docs/api-viewer/index.html)
- [Documentation Rust](https://doc.rust-lang.org/)
- [Proxmox VE](https://www.proxmox.com/)

