variable "REGISTRY_USER" {
  type = string
  default = ""
}

variable "REGISTRY_PASSWORD" {
  type = string
  default = ""
}

variable "TIMESTAMP" {
  type = string
  default = "{{timestamp}}"
}

job "website-stefanolivier-staging" {
  namespace = "default"

  meta {
    TIMESTAMP = var.TIMESTAMP
  }

  constraint {
    attribute = "${meta.node_group_web}"
    value = "true"
  }

  update {
    max_parallel      = 1
    health_check      = "task_states"
    min_healthy_time  = "10s"
    healthy_deadline  = "5m"
    progress_deadline = "10m"
    auto_revert       = true
    auto_promote      = true
    canary            = 1
  }

  group "website" {
    network {
      port "http" { to = 8000 }
      port "ssr" { to = 13714 }
    }

    task "app" {
      driver = "docker"

      config {
        image = "registry.stefanolivier.com/website-stefanolivier-staging:latest"

        auth {
          username = var.REGISTRY_USER
          password = var.REGISTRY_PASSWORD
        }

        ports = ["http", "ssr"]
      }

      service {
        name = "website-stefanolivier-staging"
        provider = "consul"
        port = "http"
      }

      service {
        name = "website-stefanolivier-staging-ssr"
        provider = "consul"
        port = "ssr"
      }

      vault {}

      template {
        data = <<-EOF
        BUILD_TIME="{{ env "NOMAD_META_TIMESTAMP" }}"
        RUST_LOG=lettre=debug,laravel=debug
        EOF

        destination = "local/env.txt"
        env         = true
      }

      template {
        data = <<EOF
        {{- with secret "kv/data/default/website-stefanolivier-staging/certs/postgres" }}{{ .Data.data.ca }}{{ end }}
        EOF

        destination = "${NOMAD_SECRETS_DIR}/certs/postgres-ca.crt"
        change_mode = "restart"
        uid = 1001
        gid = 1001
        perms = "600"
      }

      template {
        data = <<EOF
        {{- with secret "kv/data/default/website-stefanolivier-staging/certs/postgres" }}{{ .Data.data.cert }}{{ end }}
        EOF

        destination = "${NOMAD_SECRETS_DIR}/certs/postgres.crt"
        change_mode = "restart"
        uid = 1001
        gid = 1001
        perms = "600"
      }

      template {
        data = <<EOF
        {{- with secret "kv/data/default/website-stefanolivier-staging/certs/postgres" }}{{ .Data.data.key }}{{ end }}
        EOF

        destination = "${NOMAD_SECRETS_DIR}/certs/postgres.key"
        change_mode = "restart"
        uid = 1001
        gid = 1001
        perms = "600"
      }

      template {
        data = <<EOF
        {{- with secret "kv/data/default/website-stefanolivier-staging/certs/smtp" }}{{ .Data.data.ca }}{{ end }}
        EOF

        destination = "${NOMAD_SECRETS_DIR}/certs/smtp-ca.crt"
        change_mode = "restart"
        uid         = 1001
        gid         = 1001
        perms       = "600"
      }
    }
  }
}
