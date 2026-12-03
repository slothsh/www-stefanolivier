variable "REGISTRY_USER" {
  type = string
}

variable "REGISTRY_PASSWORD" {
  type = string
}

variable "IMAGE_TAG" {
  type = string
}

variable "APP_URL" {
  type = string
}

variable "TIMESTAMP" {
  type    = string
  default = "{{timestamp}}"
}

job "website-stefanolivier-staging" {
  namespace = "default"

  meta {
    TIMESTAMP = var.TIMESTAMP
  }

  constraint {
    attribute = "${meta.node_group_web}"
    value     = "true"
  }

  update {
    max_parallel      = 1
    health_check      = "checks"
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
    }

    task "app" {
      driver       = "docker"
      kill_timeout = "35s"

      env {
        STAGING_APP_URL = var.APP_URL
      }

      config {
        image = "registry.stefanolivier.com/website-stefanolivier-staging:${var.IMAGE_TAG}"
        auth {
          username = var.REGISTRY_USER
          password = var.REGISTRY_PASSWORD
        }
        ports = ["http"]
      }

      service {
        name     = "website-stefanolivier-staging"
        provider = "consul"
        port     = "http"

        check {
          name     = "http-health"
          type     = "http"
          path     = "/up"
          header {
            Host = ["${replace(replace(var.APP_URL, "https://", ""), "/", "")}"]
          }
          interval = "10s"
          timeout  = "2s"
        }
      }

      vault {}

      template {
        data                 = file("website2/.env.production.tpl")
        destination          = "${NOMAD_SECRETS_DIR}/app.env"
        env                  = true
        change_mode          = "restart"
        error_on_missing_key = true
        perms                = "600"
      }

      template {
        data        = "{{ with secret \"kv/data/default/website-stefanolivier/certs/postgres\" }}{{ .Data.data.ca }}{{ end }}"
        destination = "${NOMAD_SECRETS_DIR}/certs/postgres-ca.crt"
        change_mode = "restart"
        error_on_missing_key = true
        uid         = 1001
        gid         = 1001
        perms       = "600"
      }

      template {
        data        = "{{ with secret \"kv/data/default/website-stefanolivier/certs/postgres\" }}{{ .Data.data.cert }}{{ end }}"
        destination = "${NOMAD_SECRETS_DIR}/certs/postgres.crt"
        change_mode = "restart"
        error_on_missing_key = true
        uid         = 1001
        gid         = 1001
        perms       = "600"
      }

      template {
        data        = "{{ with secret \"kv/data/default/website-stefanolivier/certs/postgres\" }}{{ .Data.data.key }}{{ end }}"
        destination = "${NOMAD_SECRETS_DIR}/certs/postgres.key"
        change_mode = "restart"
        error_on_missing_key = true
        uid         = 1001
        gid         = 1001
        perms       = "600"
      }
    }
  }
}
