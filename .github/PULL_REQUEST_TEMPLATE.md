name: Проверка изменений
description: Заполните, пожалуйста — так быстрее ревью

body:
  - type: textarea
    id: what
    attributes:
      label: Что изменилось
      description: Коротко: какая идея и почему так.
    validations:
      required: true

  - type: textarea
    id: how
    attributes:
      label: Как проверить
      description: Шаги, по которым видно, что изменение работает.
    validations:
      required: true

  - type: textarea
    id: checks
    attributes:
      label: Проверки
      description: |
        Отметьте, что запускали локально:
        - [ ] `npm run check`
        - [ ] `npm test`
        - [ ] `npm run test:rust`
      value: |
        - [ ] `npm run check`
        - [ ] `npm test`
        - [ ] `npm run test:rust`

  - type: dropdown
    id: area
    attributes:
      label: Что затронуто
      options:
        - Только компьютер
        - Только телефон
        - Общее ядро (компьютер и телефон)
    validations:
      required: true

  - type: textarea
    id: notes
    attributes:
      label: Заметки
      description: Скриншоты, альтернативы, что осталось недоделанным.
